# Schedules: pause and resume (draft amendment)

Part of [a person's schedules (v1)](../schedules-v1.md).

**Draft, not accepted by the owner.** Built in the orchestrator, tested with the in-process fake agent only; adam-rs does not serve it yet. It changes nothing for an agent that does not declare it.

The [kill switch](../kill-switch.md) needs to stop an agent's own clock. An agent that wants to be paused declares `{"pause": true}` in the `params` of its `schedules/v1` card entry (read on each call). Any other value is no declaration.

| Operation | Message metadata under the extension's URI | Answer (`schedules` data part) |
|---|---|---|
| `pause` | `{"op": "pause", "id": "<the agent's id>"}` | `{"paused": "<id>"}` |
| `resume` | `{"op": "resume", "id": "<the agent's id>"}` | `{"resumed": "<id>"}` |

- **Pause** stops firing and keeps the schedule and its timetable. A paused schedule counts no missed slot. A task already running finishes.
- **Resume** arms the first slot after the call. A slot that fell during the pause is never fired. A one-time (`at`) schedule whose instant passed is spent without firing.
- Both are idempotent. A foreign or unknown id is `invalid params`, as for `delete`.
- `create` and `list` records carry `"paused": true` while paused.

See [who calls it](pause-callers.md).
