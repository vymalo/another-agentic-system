# Frames: a fork

| Log event | Context | Frames |
|---|---|---|
| `thread_forked{from:{threadId, seq}, kind, title, description?, target}` | where the copy of the parent's events ends; any state | A run the copy left open (a cut before a message sent mid-run) is closed as `thread_state{cancelled}` closes one: `SUBAGENT_FINISHED{result:{status:"canceled"}}` → `STATE_SNAPSHOT` → `RUN_FINISHED{outcome:{type:"cancelled"}}`. The projection forgets the finished job as `job_started` does (interrupt, surfaces, steps, attempt, pushed commit) **and the UI catalog**. Then a late-event run: `RUN_STARTED{runId:"run-<seq>"}` → `ACTIVITY_SNAPSHOT{messageId:"fork-<seq>", activityType:"vymalo.fork", content:{from, kind, title, target, at}, metadata:{"vymalo.actor"}}` → `STATE_SNAPSHOT{thread.state:"done", thread.title:<the parent's, as it was>, thread.description:<the parent's, if any>, thread.forkedFrom}` → `RUN_FINISHED{outcome:{type:"success"}}` ([forks](../thread/fork.md)) |
