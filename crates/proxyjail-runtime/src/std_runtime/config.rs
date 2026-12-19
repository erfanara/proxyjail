use std::{io, net::SocketAddr, time::Duration};

use super::proxy::{Proxy, ProxyChain};

#[derive(Debug, Clone)]
pub struct StdRuntimeConfig {
    pub listen_addr: SocketAddr,
    pub pending_timeout: Duration,
    pub cleanup_interval: Duration,
    /// Proxy chain used for upstream connections. An empty chain connects
    /// directly.
    pub chain: ProxyChain,
}

impl Default for StdRuntimeConfig {
    fn default() -> Self {
        Self {
            listen_addr: SocketAddr::from(([127, 0, 0, 1], 10000)),
            pending_timeout: Duration::from_secs(10),
            cleanup_interval: Duration::from_millis(250),
            chain: ProxyChain::new(vec![Proxy::new(SocketAddr::from((
                [127, 0, 0, 1],
                2080,
            )))]),
        }
    }
}

impl StdRuntimeConfig {
    pub(super) fn validate(&self) -> io::Result<()> {
        if self.chain.options.connect_timeout.is_zero()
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
