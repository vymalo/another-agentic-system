# Schedules (v1): when it fires

Part of [A person's schedules (v1)](../schedules-v1.md). Timetables are on [their page](timetables.md), the credential on [its page](credential.md).

The orchestrator fires what is due, once, from any replica. The message lands in the schedule's thread **as if the person had sent it**, with the same checks and the same job or steer. Its `user_message` has `origin: "schedule"` so a client can label it. The first firing makes the thread and later ones reuse it. Deleting a schedule keeps the thread.

A firing is at most once. If the message is refused for a reason of the moment, the schedule has moved on and the next time is armed.

**A late firing fires once.** After downtime a due schedule fires once and arms the next time after that moment: no replay of missed slots. A missed `at` fires late, up to 24 hours after its time. After that, or if its time fell in a block, it stops as `missed` without firing. `lastRefusal` says why a firing was held; the next success clears it.

**A block skips the slot.** While the [kill switch](../kill-switch.md) blocks the owner, nothing fires. A slot that came due *during* the block is not fired late after the lift: the schedule waits for its next slot. A slot due before the block still fires once, late. A one-time schedule whose instant fell in a block stops as `missed`.
