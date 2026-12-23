# Schedules: refusals of the moment

Part of [a person's schedules (v1)](../schedules-v1.md), [stopping](stopping.md).

A refusal sets `lastRefusal`. The next firing that succeeds clears it.

| `lastRefusal` | The firing | The slot |
|---|---|---|
| `allowance` | refused after the claim: the allowance is spent | lost; the next time is armed |
| `agent_unavailable` | refused after the claim: the agent was unreachable | lost; the next time is armed |
| `other` | refused after the claim, for another reason such as a store, or a thread on [a person's own model](../model-pick-v1/own.md) | lost; the next time is armed |
| `blocked` | held before the claim: the [kill switch](../kill-switch.md) holds the person. An `admin` is never held. Roles are the schedule's current ones. | kept: a time due in the block is not sent late, and the schedule sends from its next time |
| `roles_stale` | held before the claim: the person, or the maker of a key that follows them, was not seen within `auth.followRoles.maxAgeHours` | kept: fires once, late, when the person is seen |

An `at` schedule stops as `missed`, without firing, in two cases. Its time fell in a block that lifts or passes 24 hours. Or it is `roles_stale` and over 24 hours late. `lastFired` stays empty and `lastRefusal` stays.

The steps of [one firing](firing.md).
