//! The optional A2A extensions of the orchestrator's own (ADR 0008), by URI.
//!
//! Each one is a convenience an agent may offer: it is detected from the live agent card, read
//! for every call and never remembered, it fails closed (a URI that is not listed exactly is not
//! offered), and an agent without it is plain A2A. The set is closed on purpose (ADR 0004): a new
//! extension is a new variant, and the compiler lists every `match` that has to learn about it.
//!
//! The URIs follow the pattern of the release-channels extension,
//! `https://agents.vymalo.com/a2a/extensions/<name>/v<n>` (decided 2026-10-01 on the owner's
//! delegation; the contract of each is a page of `docs/api/`). A breaking change is a new URI,
//! never an edit of the old one: `ui-catalog/v2` replaced `ui-catalog/v1` at the A2UI v1.0
//! cutover (ADR 0075).
//!
//! The release-channels extension, A2UI, `access-tier/v1` and `child-sessions/v1` are not here:
//! each has its own reading of the card (the releases a card offers; the A2UI versions it speaks;
//! the tiers it honours; the helpers it runs as sessions), because each carries parameters the
//! orchestrator uses. These carry none on the card; `uploads/v1` carries its limits in the
//! message (`docs/api/uploads-v1.md`).

use std::fmt;

/// The URI of `thread-tools/v1`: the per-thread MCP endpoint an agent may call (ADR 0019).
pub const THREAD_TOOLS_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/thread-tools/v1";
/// The URI of `ui-catalog/v2`: the UI's component catalog sent with the messages (ADR 0023,
/// amended by ADR 0075). `ui-catalog/v1` is retired and no longer detected.
pub const UI_CATALOG_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/ui-catalog/v2";
/// The URI of `steps/v1`: the agent's work reported as nested steps (ADR 0025).
pub const STEPS_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/steps/v1";
/// The URI of `mentions/v1`: agents the person addressed, sent as structured references
/// (ADR 0026).
pub const MENTIONS_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/mentions/v1";
/// The URI of `text-stream/v1`: an agent's reply streamed as it is written, relayed live and
/// never stored (ADR 0027; the fifth extension, decided on the owner's delegation on 2026-10-01).
pub const TEXT_STREAM_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/text-stream/v1";
/// The URI of `steer/v1`: a message sent to a task that is running, which the agent reads at its
/// next step (ADR 0036; the contract is `docs/api/steer-v1.md`).
pub const STEER_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/steer/v1";

/// The URI of `usage/v1`: the tokens of each model call and a task's totals (ADR 0056; the
/// contract is `docs/api/usage-v1.md`).
pub const USAGE_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/usage/v1";

/// The URI of `uploads/v1`: large files that go straight to the artifact store by a presigned URL
/// the thread tools give (ADR 0058; the contract is `docs/api/uploads-v1.md`).
pub const UPLOADS_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/uploads/v1";

/// The URI of `file-refs/v1`: a person's files named by id in the message's data parts, never by
/// link and never by bytes (ADR 0128, amended; the contract is `docs/api/file-refs-v1.md`).
pub const FILE_REFS_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/file-refs/v1";

/// The URI of `schedules/v1`: a caller creates, lists and deletes schedules the agent keeps, and
/// each firing is an ordinary task of the caller's in the context `schedule/<id>@<due>`
/// (adam-rs; the orchestrator's use of it is `docs/api/schedules-v1.md`, `source: "agent"`).
pub const SCHEDULES_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/schedules/v1";

/// The URI of `memory/v1`: a verified person lists and deletes what agents learned, and the owner of a
/// project everything its agents learned in it (adam-rs; the orchestrator's use of it is
/// `docs/api/shared-projects-v1/memory.md`).
///
/// **Not a [`KnownExtension`]**: the A2A adapter reads the operations from the card's `params`.
pub const MEMORY_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/memory/v1";

/// The URI of `questions/v1`: the agent asks the person a set of questions and reads the answer
/// as data (ADR 0129; the contract is `docs/api/questions-v1.md`). No `params` on the card.
pub const QUESTIONS_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/questions/v1";

/// The URI of `approvals/v1`: the agent holds a tool call and the person answers allow or refuse
/// by the call's id (ADR 0135, experimental; the contract is `docs/api/approvals-v1.md`). No
/// `params` on the card.
pub const APPROVALS_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/approvals/v1";

/// The URI of `prompt-statement/v1`: the orchestrator's statement and the person's envelope on a
/// message (ADR 0087, the cloud path; adam-rs ADR 0077). **Not a [`KnownExtension`]**: the shared
/// prompt-signature contract proposes it, so the A2A client gates on this exact URI read from the
/// live card itself, and the index row and the card's reading stay ANR-903's.
pub const PROMPT_STATEMENT_EXTENSION: &str =
    "https://agents.vymalo.com/a2a/extensions/prompt-statement/v1";

/// An extension of the orchestrator's own that a live agent card can list.
///
/// A variant names what a card may offer. Whether the orchestrator already acts on it is up to
/// the slice that builds it: until then the capabilities document tells a client that the agent
/// offers it, and no message changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KnownExtension {
    /// `thread-tools/v1` ([`THREAD_TOOLS_EXTENSION`]).
    ThreadTools,
    /// `ui-catalog/v2` ([`UI_CATALOG_EXTENSION`]).
    UiCatalog,
    /// `steps/v1` ([`STEPS_EXTENSION`]).
    Steps,
    /// `mentions/v1` ([`MENTIONS_EXTENSION`]).
    Mentions,
    /// `text-stream/v1` ([`TEXT_STREAM_EXTENSION`]).
    TextStream,
    /// `steer/v1` ([`STEER_EXTENSION`]).
    Steer,
    /// `usage/v1` ([`USAGE_EXTENSION`]).
    Usage,
    /// `uploads/v1` ([`UPLOADS_EXTENSION`]).
    Uploads,
    /// `schedules/v1` ([`SCHEDULES_EXTENSION`]).
    Schedules,
    /// `file-refs/v1` ([`FILE_REFS_EXTENSION`]).
    FileRefs,
    /// `questions/v1` ([`QUESTIONS_EXTENSION`]).
    Questions,
    /// `approvals/v1` ([`APPROVALS_EXTENSION`]).
    Approvals,
    /// `model-relay/v1` ([`MODEL_RELAY_EXTENSION`](crate::MODEL_RELAY_EXTENSION)).
    ModelRelay,
}

impl KnownExtension {
    /// Every extension, in the order of the declaration.
    pub const ALL: [KnownExtension; 13] = [
        KnownExtension::ThreadTools,
        KnownExtension::UiCatalog,
        KnownExtension::Steps,
        KnownExtension::Mentions,
        KnownExtension::TextStream,
        KnownExtension::Steer,
        KnownExtension::Usage,
        KnownExtension::Uploads,
        KnownExtension::Schedules,
        KnownExtension::FileRefs,
        KnownExtension::Questions,
        KnownExtension::Approvals,
        KnownExtension::ModelRelay,
    ];

    /// The extension's URI, as a card lists it and as a message activates it.
    pub const fn uri(self) -> &'static str {
        match self {
            KnownExtension::ThreadTools => THREAD_TOOLS_EXTENSION,
            KnownExtension::UiCatalog => UI_CATALOG_EXTENSION,
            KnownExtension::Steps => STEPS_EXTENSION,
            KnownExtension::Mentions => MENTIONS_EXTENSION,
            KnownExtension::TextStream => TEXT_STREAM_EXTENSION,
            KnownExtension::Steer => STEER_EXTENSION,
            KnownExtension::Usage => USAGE_EXTENSION,
            KnownExtension::Uploads => UPLOADS_EXTENSION,
            KnownExtension::Schedules => SCHEDULES_EXTENSION,
            KnownExtension::FileRefs => FILE_REFS_EXTENSION,
            KnownExtension::Questions => QUESTIONS_EXTENSION,
            KnownExtension::Approvals => APPROVALS_EXTENSION,
            KnownExtension::ModelRelay => crate::MODEL_RELAY_EXTENSION,
        }
    }

    /// The extension whose URI is exactly `uri`: a near miss (another version, a trailing slash,
    /// another scheme or case) is not an extension this build knows.
    pub fn from_uri(uri: &str) -> Option<Self> {
        KnownExtension::ALL.into_iter().find(|e| e.uri() == uri)
    }
}

impl fmt::Display for KnownExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.uri())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_extension_round_trips_through_its_uri() {
        for ext in KnownExtension::ALL {
            assert_eq!(KnownExtension::from_uri(ext.uri()), Some(ext));
        }
    }

    #[test]
    fn the_uris_are_distinct_and_follow_the_pattern() {
        let uris: std::collections::BTreeSet<_> =
            KnownExtension::ALL.iter().map(|e| e.uri()).collect();
        assert_eq!(uris.len(), KnownExtension::ALL.len());
        for uri in &uris {
            assert!(uri.starts_with("https://agents.vymalo.com/a2a/extensions/"));
            let version = uri.rsplit_once('/').map_or("", |(_, version)| version);
            assert!(
                version
                    .strip_prefix('v')
                    .is_some_and(|n| n.parse::<u32>().is_ok()),
                "{uri}"
            );
        }
        assert_eq!(
            KnownExtension::FileRefs.uri(),
            "https://agents.vymalo.com/a2a/extensions/file-refs/v1"
        );
        assert_eq!(
            KnownExtension::Approvals.uri(),
            "https://agents.vymalo.com/a2a/extensions/approvals/v1"
        );
        // the catalog's contract broke at the A2UI v1.0 cutover: it is the one v2 (ADR 0075)
        assert_eq!(
            KnownExtension::UiCatalog.uri(),
            "https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"
        );
    }

    #[test]
    fn only_the_exact_uri_counts() {
        for near in [
            "https://agents.vymalo.com/a2a/extensions/ui-catalog/v1",
            "https://agents.vymalo.com/a2a/extensions/ui-catalog/v2/",
            "http://agents.vymalo.com/a2a/extensions/ui-catalog/v2",
            "https://agents.vymalo.com/a2a/extensions/UI-catalog/v2",
            "https://agents.vymalo.com/a2a/extensions/release-channels/v1",
            "",
        ] {
            assert_eq!(KnownExtension::from_uri(near), None, "{near}");
        }
    }
}
