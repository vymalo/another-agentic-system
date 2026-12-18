# A2A extension: child sessions (v1): Verified and unverified (2026-11-18), part 3

Part 3 of [A2A extension: child sessions (v1): Verified and unverified (2026-11-18)](verified-and-unverified-2026-11-18.md).

*Checked 2026-11-28:* the record of this run is [#653](https://github.com/vymalo/another-agentic-system/pull/653) (its description and the author's gate comment, 2026-11-27, run by hand). No green CI run of that section was found. And a later hand run on the current pin `5883708` recorded on [#663](https://github.com/vymalo/another-agentic-system/pull/663) (2026-11-28, `dev/agents-e2e.sh` exit 0).
- *Verified 2026-11-18* by reading adam-rs after its child-sessions slice merged (adam-rs #173). Adam writes `round.state` with the protobuf JSON names (`TASK_STATE_COMPLETED`, and `null` when it cannot read the state), not the plain words (`crates/adam-a2a-runtime/src/child_sessions.rs`, `a2a_state_word`; `crates/adam-a2a/src/push/cursor.rs`). The examples above use that spelling; the orchestrator's reader accepts both.

Next: [part 4](verified-and-unverified-2026-11-18-4.md).
