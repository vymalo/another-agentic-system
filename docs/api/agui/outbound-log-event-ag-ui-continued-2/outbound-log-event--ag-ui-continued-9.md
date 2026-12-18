# AG-UI binding: Outbound: log event → AG-UI (continued) (9 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `handoff_proposed{from, to, proposal?, note?, autoAfter?, expiresAfter?}` ([ADR 0074](../../../architecture/09-architecture-decisions.md), amended 2026-12-12) | A member's hand-off waits for the person. `proposal` is its number from 1, `note` the member's text, and the two seconds the timers the preset set | `ACTIVITY_SNAPSHOT{messageId:"handoff-<proposal>", activityType:"vymalo.handoff", replace:true, content:{proposal, from, to, note?, state:"pending", autoAfter?, expiresAfter?, at}, metadata:{"vymalo.actor"}}`, in the run (one that arrives with no run open opens one and closes it). The pending interrupt is `int-<seq>` with reason `handoff`, **no** `responseSchema` and **no** `metadata`, and a `message` of the core's words, `@from hands off to @a, @b`, never the note. The thread blocks by the `thread_state{blocked}` the team's writer appends, and the run ends in that interrupt. The person answers with the procedure `decideHandoff`, not a `resume`. The owner's alone: a reader of a shared thread sees it inert. See [Teams](../../teams-v1.md#answering-a-hand-off) |
