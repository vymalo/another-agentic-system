# Frames: hand-offs

The owner's alone (a reader sees it inert). It can arrive with no run open, and then opens one and closes it (a late-event run).

| Log event | Context | Frames |
|---|---|---|
| `handoff_proposed{from, to, proposal?, note?, autoAfter?, expiresAfter?}` | a member's hand-off waits for the person. `proposal` counts from 1, `note` is the member's text, the two seconds are the preset's timers | `ACTIVITY_SNAPSHOT{messageId:"handoff-<proposal>", activityType:"vymalo.handoff", replace:true, content:{proposal, from, to, note?, state:"pending", autoAfter?, expiresAfter?, at}, metadata:{"vymalo.actor"}}`, in the run. The interrupt is `int-<seq>` with reason `handoff`, **no** `responseSchema` or `metadata`, and the core's `message` `@from hands off to @a, @b`, never the note. The team's `thread_state{blocked}` blocks the thread and the run ends in that interrupt. The person answers with `decideHandoff`, not a `resume` ([teams](../../teams-v1/answering.md)) |
| `handoff_decided{decision}` (`approve`, `edit{note}`, `redirect{to}`, `stop`, `auto`, `expired`) | the person or the timer answered (the event's actor says which) | The same card (`replace:true`) with `state` `approved`, `edited`, `redirected`, `stopped`, `auto` or `expired`, the `decision`, and for an edit its `note`, for a redirect its `to`. The interrupt ends and the thread leaves `blocked` as when a person answers; the run stays open until the `thread_state` of what the decision started. No hand-off waiting: nothing said. A message of the person while one waits ends it: `state:"superseded"` |
