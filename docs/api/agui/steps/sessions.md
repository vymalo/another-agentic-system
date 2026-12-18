# Child sessions as subagents

A helper the agent runs as a **session** ([`child-sessions-v1.md`](../../child-sessions-v1.md), ADR 0072) has a thread of its own, the child. In the parent's stream it has a **subagent** named after the helper and a `vymalo.session` card.

![A session across rounds in the parent's stream](sessions.svg)

- **Card** `session-<seq>` ([fields](../outbound/frames-sessions.md)), said again with `replace: true` at every event of the session. `round` is the newest round the log names; `report` is how it ended (`done`, `failed`, `canceled`, `blocked`). `agent` and `description` are an agent's words, **untrusted**: render as text. It is not attributed to a subagent: it outlives the round.
- **Subagent.** Its id is `sub-session-<seq>` (the `seq` of `child_session_opened`); one started by a later report is `sub-session-<seq>-<seq of that report>`, so no id is used twice in a run.
- **`SUBAGENT_STARTED` metadata:** `vymalo.actor`, `vymalo.at`, `vymalo.childThread` (the child thread's id, `GET /api/threads/{id}`) and `vymalo.session` (the agent's id of the session).
- **Nesting.** `parentSubagentRunId` is the agent's invocation **when one is open** at the event, else absent. A session event never opens, reopens or names an invocation, so a late report on a finished thread gets no agent turn.
- **Blocked is not the end.** A `blocked` round waits for the person: the card says `working` and `blocked`, the subagent ends **suspended**. If the round goes on and ends otherwise, the core reports it again and that starts a subagent of its own.
- **Failed:** `SUBAGENT_ERROR{code:"session_failed"}`; the card names the round.
