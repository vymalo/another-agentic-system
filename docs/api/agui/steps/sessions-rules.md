# Child sessions: late rounds and forks

- **A round that outlives its invocation.** A helper may outlive the agent's task. The subagents under the invocation end with it (`SUBAGENT_FINISHED`, outcome `suspended`, **not** canceled: the work goes on); those that started with no invocation end when the run does; the card keeps saying what it said. The report arrives later, with the thread finished, as a run of its own (`run-<seq>`) that holds the subagent, the card and the end.
- **Said once.** A session the log opened already, a report that says what the last said, a report of an earlier round, a close already said, and a report or close of a session never seen opened change nothing: no frame, no resume point.
- **A client that joins** while a round runs gets its `SUBAGENT_STARTED` in the preamble, after the invocation's, the steps' and the asks'.
- **A fork** copies the events and so the cards. At `thread_forked` the open run ends as a cancelled one (the sessions' subagents suspended), and every copied card that was not closed is said again as `closed` in the fork's own run, since a fork has no session and no later report can come.
- **Not in the state.** `STATE_SNAPSHOT.thread` has no `childOf`: the web reads it from `GET /api/threads/{id}`, refetched when the thread's `lastSeq` moves.
- **The child's stream** is ordinary, except that its `job_started` names the round it follows (`vymalo.job` with `round: {number, by?}`; job 1 for the first round, which no message started).
