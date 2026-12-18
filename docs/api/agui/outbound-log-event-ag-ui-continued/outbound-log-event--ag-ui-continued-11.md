# AG-UI binding: Outbound: log event → AG-UI (continued) (11 of 19)

[All parts](../outbound-log-event-ag-ui-continued.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `thread_suggested{job, suggestions}` (ADR 0035, amended 2026-11-28) | A model wrote the next things the person could say, after the final answer of `job` (`done` or `blocked`), at most once per job | A card, not the thread's state: `ACTIVITY_SNAPSHOT{messageId:"suggestions-<job>", activityType:"vymalo.suggestions", content:{job, suggestions, at}}` — at most 3 strings of at most 80 characters each. **Inside a run**: the card. **Outside any run** with the thread finished or waiting: a producer-initiated run of its own, `RUN_STARTED{runId:"run-<seq>"}` → the card → the run's close by the state the thread is in (as for a title), which a client with nothing else to show for it drops. **Outside a run with the thread active**: the run opens. The suggestions **fill the message box and never send** ([ADR 0013](../../../architecture/09-architecture-decisions.md), rule 7). See [Suggestions](../suggestions/suggestions.md#suggestions) |
