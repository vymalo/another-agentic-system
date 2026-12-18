//! The keys that are reserved: named in the contract, built by a later PR, and refused until then
//! so that a file never holds a setting that silently does nothing.
//!
//! The table is the "reserved" rows of [`docs/api/config.md`](../../../../docs/api/config/every-key/every-key.md#every-key).
//! A reserved key is reported as reserved, naming the change that brings it, not as unknown.

/// A reserved key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reserved {
    /// The key path in dotted form. A reserved key reserves everything under it.
    pub path: &'static str,
    /// The change that brings it.
    pub by: &'static str,
}

/// Every reserved key.
pub const RESERVED: &[Reserved] = &[
    Reserved {
        path: "tasks.turnSummary",
        by: "a later task of ADR 0035 that has no PR yet",
    },
    Reserved {
        path: "tasks.stepLabel",
        by: "a later task of ADR 0035 that has no PR yet",
    },
];

/// The reservation that covers `path` (dotted, such as `tasks.title.system`), if any.
pub fn reserved(path: &str) -> Option<&'static Reserved> {
    RESERVED.iter().find(|r| {
        path == r.path
            || path
                .strip_prefix(r.path)
                .is_some_and(|rest| rest.starts_with(['.', '[']))
    })
}

/// A key that was removed: it did something once and a build that reads it would silently do
/// nothing, so a file that still names it is refused, with the reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Removed {
    /// The key path in dotted form; a segment `*` stands for any name (an endpoint's, for one).
    pub path: &'static str,
    /// What replaces it and why, for the message.
    pub why: &'static str,
}

/// Every removed key.
pub const REMOVED: &[Removed] = &[Removed {
    path: "models.endpoints.*.apiKey",
    why: "the orchestrator holds no model key and sends no bearer (ADR 0123, ADR 0126): a utility \
          call carries the person's signed prompt and is signed in process with the orchestrator's own leaf (`leaf`)",
}];

/// The removal that covers `path` (dotted, such as `models.endpoints.default.apiKey`), if any.
pub fn removed(path: &str) -> Option<&'static Removed> {
    REMOVED.iter().find(|r| {
        let mut want = r.path.split('.');
        let mut got = path.split('.');
        loop {
            match (want.next(), got.next()) {
                (Some(w), Some(g)) if w == "*" || w == g => {}
                (None, _) => return true,
                _ => return false,
            }
        }
    })
}
