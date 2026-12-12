//! The classes of data a retention sweep removes (ADR 0094), the one label of the counter
//! `retention_removed_total{class}`.
//!
//! The label values are fixed strings. A class names a kind of data, never a thread, a person,
//! an agent or a path.

/// A class of data a retention sweep removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RetentionClass {
    /// Idle threads erased after `retention.threads.days`.
    Threads,
    /// Finished inbox rows removed after `retention.inboxDays`.
    Inbox,
    /// Watches of idle threads, removed with the inbox rows.
    Watches,
    /// Finished runs of the local agents, with their journals, after `retention.agentJournalDays`.
    AgentJournal,
    /// Objects of idle threads, removed after `retention.filesDays`.
    FilesByAge,
    /// Objects no artifact names, removed after `retention.orphanFilesDays`.
    OrphanFiles,
}

impl RetentionClass {
    /// Every class, in the order the counter lists them.
    pub const ALL: [RetentionClass; 6] = [
        RetentionClass::Threads,
        RetentionClass::Inbox,
        RetentionClass::Watches,
        RetentionClass::AgentJournal,
        RetentionClass::FilesByAge,
        RetentionClass::OrphanFiles,
    ];

    /// The label value.
    pub const fn as_str(self) -> &'static str {
        match self {
            RetentionClass::Threads => "threads",
            RetentionClass::Inbox => "inbox",
            RetentionClass::Watches => "watches",
            RetentionClass::AgentJournal => "agent_journal",
            RetentionClass::FilesByAge => "files_by_age",
            RetentionClass::OrphanFiles => "orphan_files",
        }
    }

    /// The position in [`ALL`](Self::ALL).
    pub const fn index(self) -> usize {
        match self {
            RetentionClass::Threads => 0,
            RetentionClass::Inbox => 1,
            RetentionClass::Watches => 2,
            RetentionClass::AgentJournal => 3,
            RetentionClass::FilesByAge => 4,
            RetentionClass::OrphanFiles => 5,
        }
    }
}
