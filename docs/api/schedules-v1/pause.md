# A person's schedules (v1): pause and resume (draft amendment)

This page is part of [A person's schedules (v1)](../schedules-v1.md).

**Draft.** The owner has not accepted this amendment. It is built in the orchestrator and tested against the in-process fake agent only. adam-rs does not serve it yet. Nothing below changes an agent that does not declare it.

The kill switch ([kill switch](../kill-switch.md)) stops a person's schedules. An agent that keeps schedules has its own clock, so the orchestrator needs a way to stop it. An agent that wants to be paused **declares** it on its card, in the `params` of its `schedules/v1` entry: `{"pause": true}`. Any other value, and no `params`, is no declaration. The card is read on each call, as for every operation.

| Operation | Message metadata under the extension's URI | Answer (`schedules` data part) |
|---|---|---|
| `pause` | `{"op": "pause", "id": "<the agent's id>"}` | `{"paused": "<id>"}` |
| `resume` | `{"op": "resume", "id": "<the agent's id>"}` | `{"resumed": "<id>"}` |

- **Pause** stops the schedule firing. It keeps the schedule and its timetable. A schedule that is paused fires nothing, and does not count a slot as missed.
- **Resume** arms the first slot **after the moment of the call**. A slot that fell while the schedule was paused is **never** fired, late or otherwise. A one-time schedule (`at`) whose instant passed while it was paused is spent without firing.
- Both are idempotent: pausing a paused schedule, or resuming one that is not paused, answers the same data and changes nothing.
- An id that is not the caller's, or does not exist, is `invalid params`, as for `delete`. A card that does not declare `pause` is answered by the agent as `invalid params`, and the orchestrator never sends the operation to it.
- `create` and `list` records carry `"paused": true` while the schedule is paused. Absent means not paused. A task already running when the schedule is paused runs to its end.

**Who calls it.** Only the orchestrator, for the kill switch. It pauses the agent-kept schedules of a person when an operator blocks them, and resumes them when the operator lifts the block. It does not use the operations for anything else, and a person has no route for them. On each pass of the schedule worker it asks the agent's `list` what is paused now. It calls only where the agent and the switch disagree, so a call that failed is made again.

**An agent that does not declare it.** Nothing is paused. The agent still runs the schedules. The orchestrator records no firing in the person's thread while they are blocked. It records none whose due time fell inside a block.
