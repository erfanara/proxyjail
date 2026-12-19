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
