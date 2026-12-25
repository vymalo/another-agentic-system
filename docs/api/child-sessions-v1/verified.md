# Child sessions: verified and unverified

Part of [child sessions (v1)](../child-sessions-v1.md).

**Read in adam-rs** (`351072b`, `9aeb53a`, `05bc4475`):

- A session is a chain of child runs in the parent's conversation, escaped, plus `/s/<session>`. The session id is round 1's run id. `SessionState` is `Working`, `Idle` or `Closed`. Five session tools exist (`crates/adam-runtime/src/session.rs`, `crates/adam-llm-agent/src/sessions.rs`).
- `round.state` uses the protobuf JSON names; the orchestrator reads both spellings.
- `start.config` behaves as [documented](start-config.md) (`child_sessions.rs`: `parse_config`, `CONFIG_OPTIONS`).
- A person's start and round ids derive from `messageId`, so a resend finds the same session or round. A round that only closes is not counted. A person's round reaches the parent's model without the person's text (adam-rs #181).

**Run by hand:** `cargo xtask dev e2e agents` on the pinned adam. A kept-open `planner` reported into the chat's turn; one child thread, not one per round; the person sent a second round and closed it. The parent's log held one `child_session_opened`, both reports and one `child_session_closed`. Recorded on [#653](https://github.com/vymalo/another-agentic-system/pull/653) and again on a later pin on [#663](https://github.com/vymalo/another-agentic-system/pull/663). The `coder-e2e` job runs it too, green on main on [2026-12-25](https://github.com/vymalo/another-agentic-system/actions/runs/51824126344).

**Run by hand on 2026-12-25**, with adam and the orchestrator built from source, adam at `139455d1`, and again at `ea19e84` for the scenario:

- `cargo xtask dev e2e agents`, its part "a person starts, steers and stops a session". Every check of it passed:
  - A person starts a session. The same request again starts no second one.
  - A message into a working round is read by that round.
  - Stop cancels the round before the model answers. A kept-open session is then idle and takes the next message. One that closes when done is closed.
  - The parent's model is told what the latest round produced, and nothing the person wrote.
  - The start past four working rounds fails in adam's words. Closing with cancel closes all four.
- The web app against the same servers: the start from the Subagents tab, the card in the parent, the steer, Stop, "Stop and send" and Close.
- The card of the chat agent lists `agents[].config` for each helper.

**Right since the pin `ea19e84`** (adam v0.45.0, [#1092](https://github.com/vymalo/another-adam-rs/pull/1092)). Both failed before it, and both were tried on an agent built with the fix:

- `start.config` and `edit.config` take whole numbers.
- `close.delete` deletes the session and answers with the session as `closed` and `deleted`.

**Unverified:**

- The orchestrator sends neither `config`, `edit` nor `close.delete`, so no scenario covers them.
- The person's part of the scenario has not run in CI yet.
