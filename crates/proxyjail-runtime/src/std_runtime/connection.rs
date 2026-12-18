use std::{
    io,
    net::TcpStream,
    thread,
    time::Duration,
};

use proxyjail_core::MatchedConnection;

use super::proxy::ProxyChain;
use super::relay;

/// Connect through the configured proxy chain and set up the synchronous
/// relay.
///
/// This replaces the old direct `fast_socks5::client::Socks5Stream::connect`
/// call (which used a hard-coded `SOCKS5_PROXY` constant) with a fully
/// configurable proxy chain (including chaining) and removes the static
/// proxy variables.
pub(super) fn dispatch(
    matched: MatchedConnection<TcpStream>,
    connect_timeout: Duration,
    chain: &ProxyChain,
) -> io::Result<()> {
    let peer_addr = matched.peer_addr;
    let destination = matched.event.original_destination;
    let pid_tgid = matched.event.pid_tgid;

    // Clone the chain so the reference doesn't escape the spawn closure.
    let chain_clone = chain.clone();

    thread::Builder::new()
        .name(format!("proxyjail-connection-{peer_addr}"))
        .spawn(move || {
            println!(
                "Matched client {peer_addr} (pid/tgid={pid_tgid}); \
                 connecting to {destination} through {}",
                chain_clone
                    .proxies
                    .iter()
                    .map(|p| p.addr.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );

            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(err) => {
                    eprintln!("Failed to create Tokio runtime: {err}");
                    return;
                }
            };

            let result = runtime.block_on(async move {
                // Apply the connect timeout to the cloned chain's options.
                let mut options = chain_clone.options.clone();
                options.set_connect_timeout(connect_timeout);

                // Establish the upstream TCP connection through the proxy chain.
                let upstream = super::proxy::connect(&chain_clone, destination)
                    .await
                    .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;

                // Extract the underlying Tokio TCP stream (std::net::TcpStream).
                let upstream = upstream.into_std()?;

                // Preserve the existing synchronous relay implementation.
                relay::relay(matched.stream, upstream)?;

                Ok::<(), Box<dyn std::error::Error>>(())
            });

            if let Err(err) = result {
                eprintln!(
                    "Connection/relay failed for {peer_addr} -> \
                     {destination}: {err}"
                );
            }
        })?;

    Ok(())
}
