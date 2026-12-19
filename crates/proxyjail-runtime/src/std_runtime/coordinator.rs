use std::{
    io,
    net::TcpStream,
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::Instant,
};

use proxyjail_core::{
    CorrelationOutcome,
    Correlator,
    PendingSide,
};

use super::{
    config::StdRuntimeConfig,
    connection::dispatch,
    message::RuntimeMessage,
};

pub(super) fn run(
    config: &StdRuntimeConfig,
    rx: Receiver<RuntimeMessage>,
) -> io::Result<()> {
    let mut correlator: Correlator<TcpStream> = Correlator::default();
    let mut last_cleanup = Instant::now();

    loop {
        match rx.recv_timeout(config.cleanup_interval) {
            Ok(RuntimeMessage::EbpfEvent(event)) => {
                let outcome = correlator.on_event(event);
                handle_outcome(outcome, config)?;
            }

            Ok(RuntimeMessage::AcceptedConnection {
                stream,
                peer_addr,
            }) => {
                let outcome = correlator.on_connection(stream, peer_addr);
                handle_outcome(outcome, config)?;
            }

            Ok(RuntimeMessage::ListenerFailed(message)) => {
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    message,
                ));
            }

            Err(RecvTimeoutError::Timeout) => {}

            Err(RecvTimeoutError::Disconnected) => {
                return Ok(());
            }
        }

        // Expire unmatched observations at the configured cleanup interval.
        if last_cleanup.elapsed() >= config.cleanup_interval {
            let expired = correlator.expire(
                Instant::now(),
                config.pending_timeout,
            );

            for (key, side) in expired.items {
                match side {
                    PendingSide::EbpfEvent => {
                        eprintln!(
                            "Timed out waiting for TCP connection matching eBPF event: {key}"
                        );
                    }

                    PendingSide::TcpConnection => {
                        eprintln!(
                            "Timed out waiting for eBPF event matching TCP connection: {key}"
                        );
                    }
                }
            }

            last_cleanup = Instant::now();
        }
    }
}

fn handle_outcome(
    outcome: CorrelationOutcome<TcpStream>,
    config: &StdRuntimeConfig,
) -> io::Result<()> {
    match outcome {
        CorrelationOutcome::Pending { key, side } => {
            match side {
                PendingSide::EbpfEvent => {
                    println!(
                        "Waiting for TCP connection matching {key}"
                    );
                }

                PendingSide::TcpConnection => {
                    println!(
                        "Waiting for eBPF event matching {key}"
                    );
                }
            }
        }

        CorrelationOutcome::Duplicate { key, side } => {
            eprintln!(
                "Duplicate pending {side:?} for {key}; dropping duplicate"
            );
        }

        CorrelationOutcome::Matched(matched) => {
            dispatch(matched, &config.chain)?;
        }
    }

    Ok(())
}
