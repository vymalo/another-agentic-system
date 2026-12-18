# A2A extension: child sessions (v1): Verified and unverified (2026-11-18)

This page is part of [A2A extension: child sessions (v1)](../child-sessions-v1.md).

## Verified and unverified (2026-11-18)

- *Verified 2026-11-18* by reading adam-rs at `351072b`: a session is a chain of child runs whose conversation is the parent's, escaped,
  with `/s/<session>` appended (`crates/adam-runtime/src/session.rs`; `Runtime::start_child_continuing` in `runtime.rs`), the session id is round 1's run
  id, `SessionState` is `Working`, `Idle` or `Closed` (`session.rs`), and the five session tools exist (`crates/adam-llm-agent/src/sessions.rs`);
  the A2A front encodes a context as `<subject>:<contextId>` (`crates/adam-a2a-runtime/src/convert.rs`, `encode_conversation`).
- *Verified* (as [`steer-v1.md`](../steer-v1.md) and [`usage-v1.md`](../usage-v1.md) say): `TaskStatusUpdateEvent` and `Task` each carry
  an optional `metadata` map, and extensions are activated by the `A2A-Extensions` header and `message.extensions`.
- *Verified 2026-11-27 (S5):* an agent's half under this page against the real agent, in `dev/agents-e2e.sh` on the pinned adam (`sha-9f90f1e`) against the orchestrator: the chat's model starts its `planner` as a kept-open session (`subagent_start`, `keep_open: true`), the round's report comes back into the chat's own turn, the session is one child thread of the parent (not one per round), the person sends that thread a second round and closes it, the parent's log holds `child_session_opened`, both reports and `child_session_closed` once, and the AG-UI stream has the parent's `vymalo.session` card and the child's `session-self` card closed. Of the person's half, send and close ran there; start, steer and stop are proven only on the WireMock agent (`dev/child-sessions-e2e.sh`). The web's cards remain unverified. *Checked 2026-11-28:* the record of this run is [#653](https://github.com/vymalo/another-agentic-system/pull/653) (its description and the author's gate comment, 2026-11-27, run by hand); no green CI run of that section was found; and a later hand run on the current pin `5883708` recorded on [#663](https://github.com/vymalo/another-agentic-system/pull/663) (2026-11-28, `dev/agents-e2e.sh` exit 0).
- *Verified 2026-11-18* by reading adam-rs after its child-sessions slice merged (adam-rs #173): adam writes `round.state` with the protobuf JSON names (`TASK_STATE_COMPLETED`, and `null` when it cannot read the state), not the plain words (`crates/adam-a2a-runtime/src/child_sessions.rs`, `a2a_state_word`; `crates/adam-a2a/src/push/cursor.rs`). The examples above use that spelling; the orchestrator's reader accepts both.
- *Built (S2c):* the orchestrator's agent side: activation on a send, a resubscribe, a `GetTask` and a `CancelTask` only for a card that offers the extension well formed, a strict bounded read of the sessions object, the events and a round's own object, and a poll of the parent task every 5 seconds while it runs (the events are a latency optimisation, so until an agent sends them, a poll is how a session is learned). Proven against the fake agent only; a real agent is unverified (*as of S2c; see S5 above for what has run since*).
- *Built (S2c, fix round):* the orchestrator activates the extension on a steer too (every request about a child context), on `ListTasks`, `GetTask`, `CancelTask`, a send and a resubscribe, each only for a card read for that very call that lists it well formed; what an agent says of sessions to a call that did not activate it is dropped, and a stream whose agent sends events is not polled (the read before its ending status still runs). A `reported` event's `report` word (`done`, `failed`, `canceled`, `blocked`) is read when `round.state` is `null`.
- *Built (S2c, fix round):* the orchestrator refuses a whole `sessions` object or event that breaks a bound: a session id, context id or helper name that is blank or holds a control or format character, a context id that two sessions share or that is the parent's own, a round whose `parentContextId` is its own context, or a description is cleaned instead (each such character becomes a space) and cut to 256 characters.
- *Read 2026-11-28 (ANR-224)* by reading adam-rs at `2a6300b`: the A2A front takes `start.config` and `edit` (adam-rs #464 and
  #546; `parse_config`, `parse_edit`, `CONFIG_OPTIONS` — the ten members of section 4, `tokenBudget`, `tools` and `denyTools`
  included), the runtime holds `SessionHeader.deleted` and `edits`, and **the front does not yet take `close.delete` nor list
  `agents[].config` on the card** (ADR 0054 slice 10, which depends on this amendment). So the two members are decided and
  written here, and no agent is verified to serve them: a client sends `delete` only to an agent known to honour it, as
  [section 6](6-closing-a-session.md#6-closing-a-session) says. The orchestrator's card reader takes `agents[].config` from this change on; a malformed
  one is no config, and nothing shows it to the person yet.
- *Verified 2026-11-28* by reading adam-rs at `05bc4475` (adam-rs #464, `crates/adam-a2a-runtime/src/child_sessions.rs`:
  `parse_config`, `config_value`, `CONFIG_OPTIONS`, `REMOTE_REFUSED`; `crates/adam-runtime/src/session.rs`: `SessionConfig`,
  `SessionBounds::admit`; `crates/adam-a2a-runtime/src/session_events.rs`): `start.config` is the seven camelCase members above,
  `null` and an empty object are "none", an unknown member is refused with the list of options, a non-number with "a whole number",
  a remote helper refuses every option but `timeLimit` and `maxRounds`, a helper whose bounds are not known refuses any `config`,
  and the admitted object is reported as `config` (camelCase, only the members set, absent when none) on the session's row and on
  each event and on a round's own object (`round_object`). `timeLimit` is **minutes** (`session.rs`, `time_limit: Option<u32>`),
  not a duration string; a double such as `20.0` is refused (`parse_config` reads `Value::Number` as `u64`). The orchestrator's reader
  ignores it: it reads the members it knows (`crates/a2a-mapping/src/child_sessions.rs`, `read`), so a session that carries a
  `config` is read as before, and nothing shows it to the person yet.
- *Verified 2026-11-19* by reading adam-rs at `9aeb53a` (`crates/adam-a2a-runtime/src/child_sessions.rs`: `parse_start`, `start_session`, `message_to_session`, `working_words`; `docs/reference/a2a-server.md` "Child sessions"): the three refusals and their words as above; a round that only closes a session is not counted; a person's start and round ids derive from `messageId`, so a resend finds the same session or round. adam-rs #181 (`60579fd`): a person's round is reported to the parent's model without the person's text.
