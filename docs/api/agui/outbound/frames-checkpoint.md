# Frames: team checkpoints

The owner's alone: a reader of a shared thread sees it inert. With no run open it is a late-event run ([runs](runs.md)).

| Log event | Context | Frames |
|---|---|---|
| `team_checkpoint{member, reason?, checkpoint?, decision?}` | a checkpoint waits for the person: a member asked (the `checkpoint` tool, or the last line of its answer) or the preset's "pause after" did. `checkpoint` is its number from 1, `reason` the member's text. With a `decision` it is the person's answer, and carries no reason | `ACTIVITY_SNAPSHOT{messageId:"checkpoint-<n>", activityType:"vymalo.checkpoint", replace:true, content:{checkpoint, member, reason, state:"pending", at}, metadata:{"vymalo.actor"}}`, in the run. The pending interrupt is `int-<seq>` with reason `checkpoint`, **no** `responseSchema`, **no** `metadata`, and a `message` of the core's words, `@member asked for a checkpoint`, never the reason. The run ends in that interrupt once the thread blocks. The answer says the same card with `state:"continued"` and `decision:{kind:"continue"}`; the interrupt ends. A later checkpoint, a hand-off or a message of the person says `state:"superseded"`. An answer with no checkpoint waiting says nothing |
