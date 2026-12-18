//! SOCKS5 proxy abstraction used by the runtime.
//!
//! Provides a small API for connecting through a (possibly chained) set of
//! SOCKS5 proxies, for both TCP and UDP.

use std::{
    net::SocketAddr,
    time::Duration,
};

use fast_socks5::client::{Config, Socks5Stream, Socks5Datagram};
use fast_socks5::{AuthenticationMethod, Socks5Command};
use fast_socks5::util::target_addr::{TargetAddr, ToTargetAddr};

/// A single SOCKS5 proxy definition: address plus optional credentials.
#[derive(Debug, Clone)]
pub struct Socks5Proxy {
    /// Address of the SOCKS5 server.
    pub addr: SocketAddr,
    /// Username for password auth, if the proxy requires it.
    pub username: Option<String>,
    /// Password for password auth, if the proxy requires it.
    pub password: Option<String>,
}

impl Socks5Proxy {
    /// Create an unauthenticated proxy entry.
    pub fn new(addr: SocketAddr) -> Self {
        Self {
            addr,
            username: None,
            password: None,
        }
    }

    /// Attach username/password credentials to this proxy.
    pub fn with_auth(mut self, username: String, password: String) -> Self {
        self.username = Some(username);
        self.password = Some(password);
        self
    }

    /// Return the credentials if this proxy requires password auth.
    pub(crate) fn auth(&self) -> Option<AuthenticationMethod> {
        match (&self.username, &self.password) {
            (Some(username), Some(password)) => Some(AuthenticationMethod::Password {
                username: username.clone(),
                password: password.clone(),
            }),
            _ => None,
        }
    }

    /// Clone this proxy with credentials attached (mutating in place).
    pub fn clone_with_auth(&self, username: &str, password: &str) -> Self {
        Self {
            addr: self.addr,
            username: Some(username.to_string()),
            password: Some(password.to_string()),
        }
    }
}

/// Options shared by every connection attempt through a proxy chain.
#[derive(Debug, Clone)]
pub struct ProxyOptions {
    /// Timeout for establishing the TCP connection to a proxy.
    pub connect_timeout: Duration,
    /// Skip the auth negotiation round-trip (server must support it too).
    pub skip_auth: bool,
}

impl Default for ProxyOptions {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(5),
            skip_auth: false,
        }
    }
}

impl ProxyOptions {
    pub fn set_connect_timeout(&mut self, timeout: Duration) -> &mut Self {
        self.connect_timeout = timeout;
        self
    }

    pub fn client_config(&self) -> Config {
        let mut config = Config::default();
        config.set_connect_timeout(self.connect_timeout);
        if self.skip_auth {
            config.set_skip_auth(true);
        }
        config
    }
}

fn socks_err(err: fast_socks5::SocksError) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Other, err.to_string())
}

/// A proxy chain: list of proxies that traffic is routed through in order.
///
/// For `connect`/`connect_with_password`, the chain is walked left to right:
/// the client connects to `chain[0]`, asks it to connect to `chain[1]`, and
/// so on; the final destination is reached through the last proxy.
///
/// For `bind`/`bind_with_password` (UDP associate), the TCP control channel
/// is walked through all proxies until the last one, which issues the UDP
/// associate.
#[derive(Debug, Clone)]
pub struct ProxyChain {
    /// Ordered list of proxies.
    pub proxies: Vec<Socks5Proxy>,
    /// Shared options (timeouts, auth toggles).
    pub options: ProxyOptions,
}

impl ProxyChain {
    /// Create a chain from proxy address strings (`host:port`).
    ///
    /// Entries that fail to parse are silently skipped.
    pub fn from_addrs(addrs: &[String]) -> Self {
        let proxies = addrs
            .iter()
            .filter_map(|s| s.parse::<SocketAddr>().ok())
            .map(Socks5Proxy::new)
            .collect();

        Self::new(proxies)
    }

    /// Create a chain from proxy definitions.
    pub fn new(proxies: Vec<Socks5Proxy>) -> Self {
        Self {
            proxies,
            options: ProxyOptions::default(),
        }
    }

    /// Set the shared options (e.g. connect timeout).
    pub fn with_options(mut self, options: ProxyOptions) -> Self {
        self.options = options;
        self
    }
}

/// Connect to `target` through the proxy chain by walking each proxy in turn.
///
/// * No proxies -> direct connection.
/// * One or more proxies -> connect to first proxy, then chain through remaining
///   proxies to reach `target`.
async fn connect_stream(
    proxies: &[Socks5Proxy],
    target: SocketAddr,
    options: &ProxyOptions,
) -> Result<tokio::net::TcpStream, std::io::Error> {
    let first_proxy = match proxies.first() {
        Some(p) => p,
        None => return tokio::net::TcpStream::connect(target).await,
    };

    // Connect to the first proxy.
    let mut socket =
        tokio::net::TcpStream::connect(first_proxy.addr).await?;

    // Walk each proxy in the chain: handshake and ask it to connect to the
    // next hop (next proxy in the chain, or the final target).
    for (idx, proxy) in proxies.iter().enumerate() {
        let next_target = if idx + 1 < proxies.len() {
            proxies[idx + 1].addr
        } else {
            target
        };

        let mut socks = Socks5Stream::use_stream(
            socket,
            proxy.auth(),
            options.client_config(),
        )
        .await
        .map_err(|e| socks_err(e))?;

        socks
            .request(
                Socks5Command::TCPConnect,
                next_target.to_target_addr().map_err(|e| e)?,
            )
            .await
            .map_err(|e| socks_err(e))?;

        socket = socks.get_socket();
    }

    Ok(socket)
}

/// Establish a TCP connection to `target` through the proxy chain.
pub async fn connect(
    chain: &ProxyChain,
    target: SocketAddr,
) -> Result<tokio::net::TcpStream, std::io::Error> {
    connect_stream(&chain.proxies, target, &chain.options).await
}

/// Establish a TCP connection to `target` through the proxy chain, using the
/// same username/password for every proxy in the chain.
pub async fn connect_with_password(
    chain: &ProxyChain,
    target: SocketAddr,
    username: &str,
    password: &str,
) -> Result<tokio::net::TcpStream, std::io::Error> {
    let proxies: Vec<Socks5Proxy> = chain
        .proxies
        .iter()
        .map(|p| p.clone_with_auth(username, password))
        .collect();

    let mut options = chain.options.clone();
    options.skip_auth = false;

    connect_stream(&proxies, target, &options).await
}

/// Bind a UDP datagram through the proxy chain.
///
/// Walks the TCP hops through all proxies until the last one, then issues a
/// UDP `ASSOCIATE` on that tunnel. A local UDP socket is bound to
/// `local_bind_addr` and connected to the proxy-side UDP address.
pub async fn bind(
    chain: &ProxyChain,
    local_bind_addr: SocketAddr,
) -> Result<Socks5Datagram<tokio::net::TcpStream>, std::io::Error> {
    if chain.proxies.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "bind requires at least one proxy",
        ));
    }

    let last_proxy = chain.proxies.last().unwrap();
    let stream =
        connect_stream(&chain.proxies, last_proxy.addr, &chain.options).await?;

    let mut socks = Socks5Stream::use_stream(
        stream,
        last_proxy.auth(),
        chain.options.client_config(),
    )
    .await
    .map_err(|e| socks_err(e))?;

    let bind_addr = TargetAddr::Ip("[::]:0".parse().unwrap());
    socks
        .request(Socks5Command::UDPAssociate, bind_addr)
        .await
        .map_err(|e| socks_err(e))?;

    let proxy_udp_addr = socks
        .get_socket_ref()
        .peer_addr()
        .map_err(|e| e)?;
    let out_sock =
        tokio::net::UdpSocket::bind(local_bind_addr).await.map_err(|e| e)?;
    out_sock.connect(proxy_udp_addr).await.map_err(|e| e)?;

    Socks5Datagram::use_socket(socks.get_socket(), out_sock)
        .await
        .map_err(|e| socks_err(e))
}

/// Bind a UDP datagram through the proxy chain, using the given
/// username/password for every proxy in the chain.
pub async fn bind_with_password(
    chain: &ProxyChain,
    local_bind_addr: SocketAddr,
    username: &str,
    password: &str,
) -> Result<Socks5Datagram<tokio::net::TcpStream>, std::io::Error> {
    if chain.proxies.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "bind requires at least one proxy",
        ));
    }

    let proxies: Vec<Socks5Proxy> = chain
        .proxies
        .iter()
        .map(|p| p.clone_with_auth(username, password))
        .collect();

    let last_proxy = proxies.last().unwrap();
    let stream =
        connect_stream(&proxies, last_proxy.addr, &chain.options).await?;

    let mut socks = Socks5Stream::use_stream(
        stream,
        last_proxy.auth(),
        chain.options.client_config(),
    )
    .await
    .map_err(|e| socks_err(e))?;

    let bind_addr = TargetAddr::Ip("[::]:0".parse().unwrap());
    socks
        .request(Socks5Command::UDPAssociate, bind_addr)
        .await
        .map_err(|e| socks_err(e))?;

    let proxy_udp_addr = socks
        .get_socket_ref()
        .peer_addr()
        .map_err(|e| e)?;
    let out_sock =
        tokio::net::UdpSocket::bind(local_bind_addr).await.map_err(|e| e)?;
    out_sock.connect(proxy_udp_addr).await.map_err(|e| e)?;

    Socks5Datagram::use_socket(socks.get_socket(), out_sock)
        .await
        .map_err(|e| socks_err(e))
}
