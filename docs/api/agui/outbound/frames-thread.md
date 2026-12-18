# Frames: title and description

The title and description are members of every `STATE_SNAPSHOT`, so their events are said as one. "Late event" is on [runs](runs.md).

| Log event | Context | Frames |
|---|---|---|
| `thread_titled{title, source}` | a person renamed the thread (`patchThread`), or a model titled it (`source: model`, after the first reply); any state | **In a run:** `STATE_SNAPSHOT` with the new `thread.title`. **Outside a run, thread finished or waiting:** a late-event run: `RUN_STARTED{runId:"run-<seq>"}` → `STATE_SNAPSHOT` → the close by the thread's state (`RUN_FINISHED{success}` for `done`, `{cancelled}` for `cancelled`, the interrupt again for a `blocked` one that waits for the user, `RUN_ERROR` again for `failed`). No message, activity or subagent frame ([titles](../thread/titles.md)) |
| `thread_described{description, source}` | a model described the thread when a job ended or paused, or a person wrote or cleared it (an empty description clears it); any state | As `thread_titled`: `thread.description` (absent when none) in a `STATE_SNAPSHOT` inside a run, or a late-event run holding that snapshot ([descriptions](../thread/descriptions.md)) |
