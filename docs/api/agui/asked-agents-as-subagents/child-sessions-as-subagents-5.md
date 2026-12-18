# AG-UI binding: Asked agents as subagents (10 of 12)

[All parts](../asked-agents-as-subagents.md)

- **Failed is an error.** `SUBAGENT_ERROR{code:"session_failed"}`; the card says which round.

- **A round that outlives its invocation.** A helper may go on after the agent's task ended. The subagents under the invocation end
  with it (`SUBAGENT_FINISHED`, outcome `suspended`, **not** canceled: the work goes on) and those that started with no invocation
  end when the run does; the card keeps saying what it said. The report arrives later, with the thread finished, as a run of its own
  (`run-<seq>`) that holds the subagent, the card and the end, and closes as the thread's state closes a run.

- **Said once.** A session the log opened already, a report that says what the last said, a report of an earlier round, and a
  close already said change nothing, and say nothing: no frame and so no resume point. A report or a close of a session the
  projection never saw opened (a log held from the middle) says nothing either.

- **A client that joins** while a round runs gets its `SUBAGENT_STARTED` in the preamble, after the invocation's, the steps' and the
  asks'.
