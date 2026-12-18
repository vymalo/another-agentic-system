# Child sessions: late rounds and forks

- **A round that outlives its invocation.** A helper may outlive the agent's task. The subagents under the invocation end with it (`SUBAGENT_FINISHED`, outcome `suspended`, **not** canceled: the work goes on). Those that started with no invocation end when the run does. The card keeps saying what it said. The report arrives later, with the thread finished, as a run of its own (`run-<seq>`) that holds the subagent, the card and the end.
- **Said once.** Five cases change nothing, with no frame and no resume point. A session the log opened already is one. A report that says what the last said is another. The rest are a report of an earlier round, a close already said, and a report or close of a session never seen opened.
- **A client that joins** while a round runs gets its `SUBAGENT_STARTED` in the preamble, after the invocation's, the steps' and the asks'.
- **A fork** copies the events and so the cards. At `thread_forked` the open run ends as a cancelled one (the sessions' subagents suspended). Every copied card that was not closed is said again as `closed` in the fork's own run. A fork has no session, so no later report can come.
- **Not in the state.** `STATE_SNAPSHOT.thread` has no `childOf`: the web reads it from `GET /api/threads/{id}`, refetched when the thread's `lastSeq` moves.
- **The child's stream** is ordinary, except that its `job_started` names the round it follows (`vymalo.job` with `round: {number, by?}`). Job 1 is the first round, which no message started.
