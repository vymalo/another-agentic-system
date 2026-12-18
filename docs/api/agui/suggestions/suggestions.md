# AG-UI binding: Suggestions (1 of 8)

[All parts](../suggestions.md)

## Suggestions

*Built 2026-11-28 ([ADR 0035](../../../architecture/09-architecture-decisions.md), its amendment of that day, ANR-1407).* After a job's
final answer (`done` or `blocked`), the orchestrator's own model is asked **at most once per job** for the next things the
person could say, from **the conversation's last exchange only** (the person's last message and the agent's final answer),
never the whole log. The answer is at most **three suggestions of at most 80 characters each**, in the thread's language by
the titles' rule, logged as one `thread_suggested{job, suggestions}` event. A slow or failed model gives **no suggestions and
no error**: the row is declined and the thread stays as it is. The suggestions **fill the message box and never send**
([ADR 0013](../../../architecture/09-architecture-decisions.md), rule 7): no action, no message and no run of the agent is caused by
reading them.

They are **scoped to the job**, not to the thread: there is no `thread.suggestions` member of the snapshot and no field of
the thread resource. A client reads them from the event:
