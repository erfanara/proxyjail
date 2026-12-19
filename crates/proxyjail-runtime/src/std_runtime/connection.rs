use std::{
    io,
    net::TcpStream,
    thread,
    time::Duration,
};

use proxyjail_core::MatchedConnection;

use super::proxy::ProxyChain;
use super::relay;

/// Connect through the configured proxy and set up the synchronous relay.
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

            let mut options = chain_clone.options.clone();
            options.set_connect_timeout(connect_timeout);
            let connect_chain =
                ProxyChain::new(chain_clone.proxies.clone()).with_options(options);

            let result = super::proxy::connect(&connect_chain, destination)
                .and_then(|upstream| relay::relay(matched.stream, upstream));

            if let Err(err) = result {
                eprintln!(
                    "Connection/relay failed for {peer_addr} -> \
                     {destination}: {err}"
                );
            }
        })?;

    Ok(())
}
