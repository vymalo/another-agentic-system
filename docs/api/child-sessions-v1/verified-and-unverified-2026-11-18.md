# A2A extension: child sessions (v1): Verified and unverified (2026-11-18)

This page is part of [A2A extension: child sessions (v1)](../child-sessions-v1.md).

## Verified and unverified (2026-11-18)

- *Verified 2026-11-18* by reading adam-rs at `351072b`: a session is a chain of child runs whose conversation is the parent's, escaped,
  with `/s/<session>` appended (`crates/adam-runtime/src/session.rs`; `Runtime::start_child_continuing` in `runtime.rs`), the session id is round 1's run
  id, `SessionState` is `Working`, `Idle` or `Closed` (`session.rs`), and the five session tools exist (`crates/adam-llm-agent/src/sessions.rs`);
  the A2A front encodes a context as `<subject>:<contextId>` (`crates/adam-a2a-runtime/src/convert.rs`, `encode_conversation`).
- *Verified* (as [`steer-v1.md`](../steer-v1.md) and [`usage-v1.md`](../usage-v1.md) say): `TaskStatusUpdateEvent` and `Task` each carry
  an optional `metadata` map, and extensions are activated by the `A2A-Extensions` header and `message.extensions`.

Next: [part 2](verified-and-unverified-2026-11-18-2.md).
