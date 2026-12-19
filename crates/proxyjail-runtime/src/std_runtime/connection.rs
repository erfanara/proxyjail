use std::{io, net::TcpStream, thread};

use proxyjail_core::MatchedConnection;

use super::proxy::ProxyChain;
use super::relay;

/// Connect through the configured proxy chain and set up the synchronous relay.
pub(super) fn dispatch(
    matched: MatchedConnection<TcpStream>,
    chain: &ProxyChain,
) -> io::Result<()> {
    let peer_addr = matched.event.client;
    let destination = matched.event.original_destination;
    let pid_tgid = matched.event.pid_tgid;

    // Clone the chain so the reference doesn't escape the spawn closure.
    let chain = chain.clone();

    thread::Builder::new()
        .name(format!("proxyjail-connection-{peer_addr}"))
        .spawn(move || {
            println!(
                "Matched client {peer_addr} (pid/tgid={pid_tgid}); \
                 connecting to {destination} through {}",
                chain
                    .proxies
                    .iter()
                    .map(|p| p.addr.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );

            let result = super::proxy::connect(&chain, destination)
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
