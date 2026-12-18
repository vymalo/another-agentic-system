# Frames: CI results

| Log event | Context | Frames |
|---|---|---|
| `ci_result{provider, repository, sha, branch?, name, conclusion, url?, summary?}` | any time: a report from a CI system, not the agent. Counted by the gate or not, every report has a card | `ACTIVITY_SNAPSHOT{messageId:"ci-<provider>-<sha>-<name>-<seq>", activityType:"vymalo.ci", replace:false, content:{name, conclusion, passed, sha, shortSha, provider, repository, branch?, url?, summary?}}`, no `subagentRunId`. No state change: the `check_result` that follows, when the report counts, does that. A report after the job ended is a late-event run ([CI](../gate/ci.md)) |
