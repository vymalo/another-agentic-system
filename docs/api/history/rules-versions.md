# Thread history: versions and the anchor

Part of [thread history pages](../history.md).

**7. Versions.** `projection` is an integer in `orch-agui-projection` (`PROJECTION_VERSION`). It rises whenever the frames written for an event already in a log could change, such as a new activity or another id rule.

- A table (`orchestrator/crates/agui-projection/tests/projection-digests.txt`) pins, per golden over a fixed `ThreadMeta`, the SHA-256 of its frames. Its first line is the version.
- A test fails when an existing line differs from the frames. A new golden adds a line and changes nothing else.
- A CI check (`cargo xtask check projection-digests`, in `orchestrator.yml`) fails a change to an existing line that does not also raise the version.
- A second CI check (`cargo xtask check schema-compat`) fails a removed or changed frame kind or field in the goldens, and a breaking change to the chat schema, unless a commit has a `BREAKING CHANGE:` footer or the PR title has a `!`. Additions pass.
- A client that stored frames of another version discards them ([ADR 0060](../../architecture/09-architecture-decisions.md)).

**8. The anchor** of a catch-up makes a stored copy checkable. A thread restored from a backup and written to again can reach a `lastSeq` above a copy's last event while telling a different story. The copy keeps the `runId` of its last settled run. A catch-up whose `anchor.runId` is not that one drops the copy.
