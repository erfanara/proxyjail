//! HTTP proxy abstraction used by the runtime.
//!
//! Supports connecting through an HTTP `CONNECT` proxy. The [`ProxyChain`]
//! structures are kept for future proxy implementations and chaining support,
//! but currently only the first proxy in the chain is used.

use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

/// A single proxy definition: address plus optional credentials.
#[derive(Debug, Clone)]
pub struct Proxy {
    /// Address of the HTTP proxy server.
    pub addr: SocketAddr,
    /// Username for Basic proxy authentication, if required.
    pub username: Option<String>,
    /// Password for Basic proxy authentication, if required.
    pub password: Option<String>,
}

impl Proxy {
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
}

/// Options shared by every connection attempt through a proxy.
#[derive(Debug, Clone)]
pub struct ProxyOptions {
    /// Timeout for establishing the TCP connection to a proxy.
    pub connect_timeout: Duration,
}

impl Default for ProxyOptions {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(5),
        }
    }
}

impl ProxyOptions {
    pub fn set_connect_timeout(&mut self, timeout: Duration) -> &mut Self {
        self.connect_timeout = timeout;
        self
    }
}

/// A proxy chain: list of proxies that traffic is routed through in order.
///
/// Chaining is not implemented yet; [`connect`] uses only the first entry.
// TODO(plan): Implement multi-hop proxy chaining; `connect` currently uses
// only the first proxy.
#[derive(Debug, Clone)]
pub struct ProxyChain {
    /// Ordered list of proxies.
    pub proxies: Vec<Proxy>,
    /// Shared options (timeouts, auth toggles).
    pub options: ProxyOptions,
}

impl ProxyChain {
    /// Create a chain from proxy address strings (`host:port`).
    ///
    /// Entries that fail to parse are silently skipped.
    // TODO(plan): Wire CLI proxy arguments through this once CLI proxy parsing
    // and validation are implemented.
    pub fn from_addrs(addrs: &[String]) -> Self {
        let proxies = addrs
            .iter()
            .filter_map(|s| s.parse::<SocketAddr>().ok())
            .map(Proxy::new)
            .collect();

        Self::new(proxies)
    }

    /// Create a chain from proxy definitions.
    pub fn new(proxies: Vec<Proxy>) -> Self {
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

/// Establish a TCP connection to `target` through the proxy chain.
///
/// * No proxies -> direct connection.
/// * One or more proxies -> connect through the first proxy only.
pub fn connect(chain: &ProxyChain, target: SocketAddr) -> io::Result<TcpStream> {
    // TODO(plan): Chain through all configured proxies instead of only the
    // first one.
    match chain.proxies.first() {
        Some(proxy) => connect_through_proxy(proxy, target, &chain.options),
        None => TcpStream::connect_timeout(&target, chain.options.connect_timeout),
    }
}

fn connect_through_proxy(
    proxy: &Proxy,
    target: SocketAddr,
    options: &ProxyOptions,
) -> io::Result<TcpStream> {
    let mut stream = TcpStream::connect_timeout(&proxy.addr, options.connect_timeout)?;
    stream.set_read_timeout(Some(options.connect_timeout))?;
    stream.set_write_timeout(Some(options.connect_timeout))?;

    let request = build_connect_request(proxy, target);
    stream.write_all(request.as_bytes())?;
    stream.flush()?;

    let mut response = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        stream.read_exact(&mut byte)?;
        response.push(byte[0]);

        if response.len() > 8 * 1024 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "proxy response headers too large",
            ));
        }

        if response.ends_with(b"\r\n\r\n") {
            break;
        }
    }

    parse_connect_response(&response)?;

    stream.set_read_timeout(None)?;
    stream.set_write_timeout(None)?;

    Ok(stream)
}

fn build_connect_request(proxy: &Proxy, target: SocketAddr) -> String {
    let authority = target.to_string();
    let mut request = format!("CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n");

    if proxy.username.is_some() || proxy.password.is_some() {
        let username = proxy.username.as_deref().unwrap_or_default();
        let password = proxy.password.as_deref().unwrap_or_default();
        let credentials = base64_encode(format!("{username}:{password}").as_bytes());
        request.push_str(&format!("Proxy-Authorization: Basic {credentials}\r\n"));
    }

    request.push_str("\r\n");
    request
}

fn parse_connect_response(response: &[u8]) -> io::Result<()> {
    let response = String::from_utf8_lossy(response);
    let status_line = response.lines().next().unwrap_or_default();
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid proxy response: {status_line:?}"),
            )
        })?;

    match status {
        200..300 => Ok(()),
        _ => Err(io::Error::other(format!(
            "proxy CONNECT failed: {status_line}"
        ))),
    }
}

fn base64_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let mut buf = [0u8; 3];
        buf[..chunk.len()].copy_from_slice(chunk);
        let n = u32::from_be_bytes([0, buf[0], buf[1], buf[2]]);
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                ALPHABET[((n >> (18 - i * 6)) & 0x3f) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_encodes_known_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"user:pass"), "dXNlcjpwYXNz");
    }

    #[test]
    fn builds_connect_request_without_auth() {
        let proxy = Proxy::new(SocketAddr::from(([127, 0, 0, 1], 8080)));
        let target = SocketAddr::from(([93, 184, 215, 14], 443));

        let request = build_connect_request(&proxy, target);

        assert_eq!(
            request,
            "CONNECT 93.184.215.14:443 HTTP/1.1\r\n\
             Host: 93.184.215.14:443\r\n\
             \r\n"
        );
    }

    #[test]
    fn builds_connect_request_with_auth() {
        let proxy = Proxy::new(SocketAddr::from(([127, 0, 0, 1], 8080)))
            .with_auth("user".into(), "pass".into());
        let target = SocketAddr::from(([127, 0, 0, 1], 80));

        let request = build_connect_request(&proxy, target);

        assert!(request.contains("Proxy-Authorization: Basic dXNlcjpwYXNz\r\n"));
    }

    #[test]
    fn parses_connect_response_status() {
        assert!(parse_connect_response(b"HTTP/1.1 200 Connection established\r\n\r\n").is_ok());
        assert!(parse_connect_response(b"HTTP/1.1 403 Forbidden\r\n\r\n").is_err());
        assert!(parse_connect_response(b"not http\r\n\r\n").is_err());
    }
}
