use std::{
    collections::HashMap,
    net::SocketAddr,
    time::{Duration, Instant},
};

use crate::EbpfEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingSide {
    EbpfEvent,
    TcpConnection,
}

pub struct MatchedConnection<C> {
    pub event: EbpfEvent,
    pub stream: C,
}

pub enum CorrelationOutcome<C> {
    /// The item was saved until its counterpart arrives.
    Pending {
        key: SocketAddr,
        side: PendingSide,
    },
    /// Both observations are now available.
    Matched(MatchedConnection<C>),
    /// Another unmatched item with the same key was already pending.
    /// The duplicate item is dropped.
    Duplicate {
        key: SocketAddr,
        side: PendingSide,
    },
}

enum Pending<C> {
    Event {
        event: EbpfEvent,
        since: Instant,
    },
    Connection {
        stream: C,
        since: Instant,
    },
}

pub struct Correlator<C> {
    pending: HashMap<SocketAddr, Pending<C>>,
}

impl<C> Default for Correlator<C> {
    fn default() -> Self {
        Self {
            pending: HashMap::new(),
        }
    }
}

#[derive(Debug, Default)]
pub struct ExpiredItems {
    pub items: Vec<(SocketAddr, PendingSide)>,
}

impl<C> Correlator<C> {
    pub fn on_event(&mut self, event: EbpfEvent) -> CorrelationOutcome<C> {
        let key = event.client;

        match self.pending.remove(&key) {
            Some(Pending::Connection { stream, .. }) => {
                CorrelationOutcome::Matched(MatchedConnection { event, stream })
            }

            Some(Pending::Event { event: existing, since }) => {
                // Keep the first pending event; drop the duplicate.
                self.pending.insert(
                    key,
                    Pending::Event {
                        event: existing,
                        since,
                    },
                );

                CorrelationOutcome::Duplicate {
                    key,
                    side: PendingSide::EbpfEvent,
                }
            }

            None => {
                self.pending.insert(
                    key,
                    Pending::Event {
                        event,
                        since: Instant::now(),
                    },
                );

                CorrelationOutcome::Pending {
                    key,
                    side: PendingSide::EbpfEvent,
                }
            }
        }
    }

    pub fn on_connection(
        &mut self,
        stream: C,
        peer_addr: SocketAddr,
    ) -> CorrelationOutcome<C> {
        match self.pending.remove(&peer_addr) {
            Some(Pending::Event { event, .. }) => {
                CorrelationOutcome::Matched(MatchedConnection { event, stream })
            }

            Some(Pending::Connection {
                stream: existing,
                since,
            }) => {
                // Keep the first pending connection; `stream` is dropped here,
                // closing the duplicate connection.
                self.pending.insert(
                    peer_addr,
                    Pending::Connection {
                        stream: existing,
                        since,
                    },
                );

                CorrelationOutcome::Duplicate {
                    key: peer_addr,
                    side: PendingSide::TcpConnection,
                }
            }

            None => {
                self.pending.insert(
                    peer_addr,
                    Pending::Connection {
                        stream,
                        since: Instant::now(),
                    },
                );

                CorrelationOutcome::Pending {
                    key: peer_addr,
                    side: PendingSide::TcpConnection,
                }
            }
        }
    }

    /// Remove unmatched observations older than `ttl`.
    /// Removing a pending TCP connection drops its stream.
    pub fn expire(&mut self, now: Instant, ttl: Duration) -> ExpiredItems {
        let mut expired = ExpiredItems::default();

        self.pending.retain(|key, pending| {
            let (since, side) = match pending {
                Pending::Event { since, .. } => (*since, PendingSide::EbpfEvent),
                Pending::Connection { since, .. } => {
                    (*since, PendingSide::TcpConnection)
                }
            };

            let keep = now.duration_since(since) < ttl;
            if !keep {
                expired.items.push((*key, side));
            }
            keep
        });

        expired
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(port: u16) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], port))
    }

    fn make_event(client_port: u16, dest_port: u16) -> EbpfEvent {
        EbpfEvent {
            pid_tgid: 42,
            client: addr(client_port),
            original_destination: addr(dest_port),
        }
    }

    #[test]
    fn matches_event_then_connection() {
        let mut correlator = Correlator::default();
        let event = make_event(1000, 2000);
        let unrelated = make_event(1001, 2001);

        assert!(matches!(
            correlator.on_event(event.clone()),
            CorrelationOutcome::Pending {
                side: PendingSide::EbpfEvent,
                ..
            }
        ));
        assert!(matches!(
            correlator.on_event(unrelated),
            CorrelationOutcome::Pending {
                side: PendingSide::EbpfEvent,
                ..
            }
        ));

        match correlator.on_connection("stream", event.client) {
            CorrelationOutcome::Matched(matched) => {
                assert_eq!(matched.event, event);
                assert_eq!(matched.stream, "stream");
            }
            _ => panic!("expected match"),
        }

        match correlator.on_connection("other", addr(1001)) {
            CorrelationOutcome::Matched(matched) => {
                assert_eq!(matched.event, make_event(1001, 2001));
                assert_eq!(matched.stream, "other");
            }
            _ => panic!("expected unrelated entry to still be pending"),
        }
    }

    #[test]
    fn matches_connection_then_event() {
        let mut correlator = Correlator::default();
        let event = make_event(1000, 2000);
        let key = event.client;

        match correlator.on_connection("stream", key) {
            CorrelationOutcome::Pending {
                key: pending_key,
                side: PendingSide::TcpConnection,
            } => assert_eq!(pending_key, key),
            _ => panic!("expected pending connection"),
        }

        match correlator.on_event(event.clone()) {
            CorrelationOutcome::Matched(matched) => {
                assert_eq!(matched.event, event);
                assert_eq!(matched.stream, "stream");
            }
            _ => panic!("expected match"),
        }
    }

    #[test]
    fn duplicate_event_keeps_first() {
        let mut correlator = Correlator::default();
        let first = make_event(1000, 2000);
        let key = first.client;

        assert!(matches!(
            correlator.on_event(first.clone()),
            CorrelationOutcome::Pending { .. }
        ));

        match correlator.on_event(make_event(1000, 3000)) {
            CorrelationOutcome::Duplicate {
                key: duplicate_key,
                side: PendingSide::EbpfEvent,
            } => assert_eq!(duplicate_key, key),
            _ => panic!("expected duplicate event"),
        }

        match correlator.on_connection("stream", key) {
            CorrelationOutcome::Matched(matched) => assert_eq!(matched.event, first),
            _ => panic!("expected first event to be preserved"),
        }
    }

    #[test]
    fn duplicate_connection_keeps_first() {
        let mut correlator = Correlator::default();
        let key = addr(1000);

        assert!(matches!(
            correlator.on_connection("first", key),
            CorrelationOutcome::Pending { .. }
        ));

        match correlator.on_connection("second", key) {
            CorrelationOutcome::Duplicate {
                key: duplicate_key,
                side: PendingSide::TcpConnection,
            } => assert_eq!(duplicate_key, key),
            _ => panic!("expected duplicate connection"),
        }

        match correlator.on_event(make_event(1000, 2000)) {
            CorrelationOutcome::Matched(matched) => assert_eq!(matched.stream, "first"),
            _ => panic!("expected first connection to be preserved"),
        }
    }

    #[test]
    fn expire_respects_ttl() {
        let mut correlator = Correlator::default();
        let event = make_event(1000, 2000);
        let event_key = event.client;
        let connection_key = addr(2000);

        correlator.on_event(event);
        correlator.on_connection("stream", connection_key);

        let kept = correlator.expire(Instant::now(), Duration::from_secs(60));
        assert!(kept.items.is_empty());

        let expired = correlator.expire(Instant::now(), Duration::ZERO);
        assert_eq!(expired.items.len(), 2);
        assert!(
            expired
                .items
                .contains(&(event_key, PendingSide::EbpfEvent))
        );
        assert!(
            expired
                .items
                .contains(&(connection_key, PendingSide::TcpConnection))
        );
    }
}
