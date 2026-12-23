# Child sessions: verified and unverified

Part of [child sessions (v1)](../child-sessions-v1.md).

**Read in adam-rs** (`351072b`, `9aeb53a`, `05bc4475`):

- A session is a chain of child runs in the parent's conversation, escaped, plus `/s/<session>`. The session id is round 1's run id. `SessionState` is `Working`, `Idle` or `Closed`. Five session tools exist (`crates/adam-runtime/src/session.rs`, `crates/adam-llm-agent/src/sessions.rs`).
- `round.state` uses the protobuf JSON names; the orchestrator reads both spellings.
- `start.config` behaves as [documented](start-config.md) (`child_sessions.rs`: `parse_config`, `CONFIG_OPTIONS`).
- A person's start and round ids derive from `messageId`, so a resend finds the same session or round. A round that only closes is not counted. A person's round reaches the parent's model without the person's text (adam-rs #181).

**Run by hand:** `cargo xtask dev e2e agents` on the pinned adam. A kept-open `planner` reported into the chat's turn; one child thread, not one per round; the person sent a second round and closed it. The parent's log held one `child_session_opened`, both reports and one `child_session_closed`. Recorded on [#653](https://github.com/vymalo/another-agentic-system/pull/653) and again on the current pin on [#663](https://github.com/vymalo/another-agentic-system/pull/663). No green CI run exists.

**Unverified:**

- The person's start, steer and stop against the real agent, and the web's cards.
- `close.delete` and the card's `agents[].config`. No agent serves them yet (adam-rs ADR 0054 slice 10).
