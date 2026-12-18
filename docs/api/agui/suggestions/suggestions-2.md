# AG-UI binding: Suggestions (2 of 8)

[All parts](../suggestions.md)

- **A live viewer** reads `ACTIVITY_SNAPSHOT{messageId:"suggestions-<job>", activityType:"vymalo.suggestions",
  content:{job, suggestions: [string], at}}`, where the event is in the log. The model's answer comes after the job's end, so
  the run is normally closed by then: the event opens a producer-initiated run of its own that holds the card and closes at
  once (as a late CI card does), which a client with nothing else to show for it drops.
- **A viewer that connects later** reads the same card where the event is in the replay, so a reopened finished thread
  still offers the suggestions of each job that asked.
- **The export** holds the `thread_suggested` event in its `events`, as it holds every event; there is no separate field.
- **A fork** starts with **no suggestions ledger**: suggestions belong to the job that asked, and the fork's jobs are its
  own, so its first job to end asks. The parent's `thread_suggested` events are copied with the prefix as history, as its
  title and description are (ADR 0029 copies the log whole): the projection says them for the parent's jobs, and what the
  fork's agent is told of the conversation has none.
