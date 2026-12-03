//! What this process counts by the kind of client the edge stamped (ADR 0119): the threads it
//! created and the messages people sent, so that use can be split by client on a dashboard as the
//! usage ledger splits it by person and month.
//!
//! The label is the kind ([`ClientKind`]) or `unknown` (a request that did not come through the
//! edge, or a kind outside the closed set): five values, never a device, a person or a thread. The
//! device the edge stamps is personal data and is never a label.
//!
//! Counted after the commit: a commit that lost a race and was tried again counts once.

use std::sync::atomic::{AtomicU64, Ordering};

use orch_core::{ClientKind, Event, EventBody};
use orch_ports::Ports;

use super::App;

/// One counter per kind and one for `unknown`.
#[derive(Debug, Default)]
struct ByKind {
    kinds: [AtomicU64; 4],
    unknown: AtomicU64,
}

impl ByKind {
    fn add(&self, kind: Option<ClientKind>) {
        let counter = match kind {
            Some(kind) => ClientKind::ALL
                .iter()
                .position(|k| *k == kind)
                .and_then(|i| self.kinds.get(i))
                .unwrap_or(&self.unknown),
            None => &self.unknown,
        };
        counter.fetch_add(1, Ordering::Relaxed);
    }

    /// Every label with its count: the kinds in their order, then `unknown`.
    fn read(&self) -> Vec<(&'static str, u64)> {
        ClientKind::ALL
            .iter()
            .zip(&self.kinds)
            .map(|(kind, counter)| (kind.as_str(), counter.load(Ordering::Relaxed)))
            .chain([(
                ClientKind::UNKNOWN_LABEL,
                self.unknown.load(Ordering::Relaxed),
            )])
            .collect()
    }
}

#[derive(Debug, Default)]
pub(crate) struct ClientCounters {
    threads: ByKind,
    messages: ByKind,
}

/// The counters by client kind, for this process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientStats {
    /// `threads_created_total{client}`: threads created by a person's request (a fork included), by
    /// the kind of client of that request.
    pub threads_created: Vec<(&'static str, u64)>,
    /// `user_messages_total{client}`: the people's messages logged, by the kind of client they were
    /// sent from (`clientKind` of the `user_message`).
    pub user_messages: Vec<(&'static str, u64)>,
}

impl<P: Ports> App<P> {
    /// The counters by client kind, for this process.
    pub fn client_stats(&self) -> ClientStats {
        ClientStats {
            threads_created: self.client_counters.threads.read(),
            user_messages: self.client_counters.messages.read(),
        }
    }

    /// Counts what a commit wrote: the thread it created, when `created` says one (with the kind of
    /// client of the request that created it), and every person's message among `events`.
    pub(crate) fn count_clients(&self, created: Option<Option<ClientKind>>, events: &[Event]) {
        if let Some(kind) = created {
            self.client_counters.threads.add(kind);
        }
        for event in events {
            if let EventBody::UserMessage(message) = &event.body {
                self.client_counters.messages.add(message.client_kind);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_counter_and_none_is_unknown() {
        let counters = ByKind::default();
        counters.add(Some(ClientKind::Phone));
        counters.add(Some(ClientKind::Phone));
        counters.add(Some(ClientKind::Agent));
        counters.add(None);
        assert_eq!(
            counters.read(),
            vec![
                ("phone", 2),
                ("desktop", 0),
                ("web", 0),
                ("agent", 1),
                ("unknown", 1)
            ]
        );
    }
}
