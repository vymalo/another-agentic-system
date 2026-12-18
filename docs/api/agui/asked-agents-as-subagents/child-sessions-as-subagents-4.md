# AG-UI binding: Asked agents as subagents (9 of 12)

[All parts](../asked-agents-as-subagents.md)

- **Metadata of `SUBAGENT_STARTED`.** `vymalo.actor` and `vymalo.at` as every attributed event, `vymalo.childThread` the child
  thread's id (a UUID: what a screen opens, `GET /api/threads/{id}`) and `vymalo.session` the agent's own id of the session.

- **Nesting.** `parentSubagentRunId` is the agent's invocation **when one is open** at the event, and absent when none is: a
  session event never opens, reopens or names an invocation, so a thread that finished, failed or was cancelled gets no agent turn
  for a late report, and a rework's invocation keeps its own id. The card is not attributed to a subagent: it outlives the round.

- **What the card says.** `{session, threadId, agent, description, keepOpen, state, round?, report?, at}`; `round` is the newest
  round the log names and `report` how it ended (`done`, `failed`, `canceled`, `blocked`). `agent` and `description` are an
  agent's words and **untrusted**: the screen renders them as text.

- **Blocked is not the end.** A `blocked` round waits for the person: the card says `working` and `blocked`, and the subagent
  ends as **suspended**, which a screen draws as waiting. When the same round goes on and ends otherwise the core reports it again,
  and that report starts a subagent of its own.
