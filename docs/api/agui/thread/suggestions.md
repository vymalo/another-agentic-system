# Suggestions

After a job's final answer (`done` or `blocked`), the orchestrator's own model is asked **at most once per job**. It is asked for the next things the person could say. It sees **the last exchange only**: the person's last message and the agent's final answer, never the whole log (ADR 0035). The answer is at most **three suggestions of at most 80 characters**, in the thread's language by the titles' rule, logged as one `thread_suggested{job, suggestions}`. A slow or failed model gives **no suggestions and no error**: the row is declined. The suggestions **fill the message box and never send** (ADR 0013, rule 7).

They are scoped to the job: no `thread.suggestions` in the snapshot or the thread resource. `tasks.suggestions` in the configuration turns it on ([`config.md`](../../config.md)); without it there is no model call and no event.

- **A live viewer** reads the `vymalo.suggestions` card `{job, suggestions: [string], at}` where the event is in the log ([frames](../outbound/frames-thread-cards.md)). The answer comes after the job's end, so it is normally a late-event run.
- **A viewer that connects later** reads the same card in the replay, so a reopened finished thread still offers each job's suggestions.
- The export holds `thread_suggested` in its `events`.
- **A fork** starts with **no suggestions ledger**: its first job to end asks. The parent's `thread_suggested` events are copied as history (ADR 0029), so the projection says them for the parent's jobs.

