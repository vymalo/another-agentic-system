# AG-UI binding: Asked agents as subagents (4 of 12)

[All parts](../asked-agents-as-subagents.md)

- **Nesting stays whole.** The core ends an ask and then the asks it asked, so the projection ends what runs under an ask
  (`SUBAGENT_FINISHED` with `result: {status: "canceled"}`, deepest first) **before** the ask's own end, which the reference
  client requires; the child's own `ask_finished`, when the log gets to it, is its activity again with what the core said.

- **An ask the log does not end** when its asker's invocation ends (a copy cut mid-ask, a log the core did not close) is
  canceled with it: the activity says `canceled` ("the asking task ended") and the subagent ends, deepest first, before the
  invocation does, so no spinner stays. **An ask that outlives a suspended invocation** (the agent waits for the person
  while its ask runs) suspends with it (`SUBAGENT_FINISHED`, `suspended`) and says its end later, in a run of its own, as the
  activity alone.

- **A client that joins** while asks run gets their `SUBAGENT_STARTED` in the preamble, parents first, after the
  invocation's and the sub-agent steps', so what follows closes something it knows.
