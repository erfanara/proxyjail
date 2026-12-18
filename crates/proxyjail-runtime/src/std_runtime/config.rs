use std::{io, net::SocketAddr, time::Duration};

use super::proxy::{Socks5Proxy, ProxyOptions};

#[derive(Debug, Clone)]
pub struct StdRuntimeConfig {
    pub listen_addr: SocketAddr,
    pub connect_timeout: Duration,
    pub pending_timeout: Duration,
    pub cleanup_interval: Duration,
    /// List of upstream SOCKS5 proxies to route traffic through.
    /// Multiple entries form a proxy chain; an empty list means direct connection.
    pub proxies: Vec<Socks5Proxy>,
    /// Shared options used for every proxy connection attempt.
    pub proxy_options: ProxyOptions,
}

impl Default for StdRuntimeConfig {
    fn default() -> Self {
        Self {
            listen_addr: SocketAddr::from(([127, 0, 0, 1], 10000)),
            connect_timeout: Duration::from_secs(5),
            pending_timeout: Duration::from_secs(10),
            cleanup_interval: Duration::from_millis(250),
            proxies: vec![Socks5Proxy::new(SocketAddr::from(([127, 0, 0, 1], 2080)))],
            proxy_options: ProxyOptions::default(),
        }
    }
}

impl StdRuntimeConfig {
    pub(super) fn validate(&self) -> io::Result<()> {
        if self.connect_timeout.is_zero()
            || self.pending_timeout.is_zero()
            || self.cleanup_interval.is_zero()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "timeouts and cleanup_interval must be non-zero",
            ));
        }

        Ok(())
    }
}
