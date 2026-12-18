# AG-UI binding: Outbound: log event → AG-UI (continued) (5 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `ci_result{provider, repository, sha, branch?, name, conclusion, url?, summary?}` (ADR 0017) | Any time: a report comes from a CI system, not the agent. Counted by the gate or not, every report has a card | `ACTIVITY_SNAPSHOT{messageId:"ci-<provider>-<sha>-<name>-<seq>", activityType:"vymalo.ci", replace:false, content:{name, conclusion, passed, sha, shortSha, provider, repository, branch?, url?, summary?}}`, no `subagentRunId`. No state change: the `check_result` that follows, when the report counts, does that. A report after the job ended opens a run of its own and closes it, like any late event. See [CI results](../verification-the-gate/ci-results-vymaloci.md#ci-results-vymaloci) |
