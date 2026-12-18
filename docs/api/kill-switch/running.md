# Kill switch: what is already going

Part of [the kill switch](../kill-switch.md).

## Running jobs

`blockPerson` cancels every queued, working or verifying job of the person, as their own Stop does. A `cancel` input goes through the log and the commit, so the log, the agent's stop request and the state follow the usual path. A thread waiting for the person (`blocked`) runs nothing and stays.

If the sweep fails for a thread, the call fails but the block stands. Call `blockPerson` again to repeat the sweep. It answers 409 `already_blocked` once the sweep is done.

## Schedules the orchestrator keeps

While the owner is blocked, a due schedule is not fired and not claimed. It stays armed; nothing is paused or deleted.

- A slot that came due **during** the block is **not fired late**. The first pass after the lift moves the schedule to its next slot and sends nothing; `lastFired` stays. A slot due before the block began fires once, late, as any late firing does.
- A one-time (`at`) schedule whose instant fell in a block stops as `missed`, without firing.
- A person who holds `admin` now is never held. The firing judges the roles the schedule has at that moment. Those are the roles it was made with, cut to the roles the person was last seen with. A person who lost `admin` is held.
- `listSchedules` and `getSchedule` show `pausedByBlock: true` on each `active` schedule of a person blocked now, and the web page says the schedule is held.
