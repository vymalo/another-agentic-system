# The kill switch

An operator can stop one person: no new work, no running jobs, no schedules, no account erasure. It can be undone. Off by default: without a `killSwitch` section nothing changes.

The identity provider still owns sign-in. The switch sits after it. It decides whether a person who is signed in may start a thread, send a message or fork one.

## Turn it on

```yaml
killSwitch: {}      # the section has no key today; writing it turns the switch on
```

## What a block stops

A person with a standing block gets 403 `person_blocked` when they start a thread, send a message (an approval too) or fork. The check runs before anything is written and before any agent is asked. It sits next to the sign-up gate and the token allowance, and runs first. It reads the person's key from the authenticated credential, so no header or body of the request changes it.

The person can still read their own threads and cancel a run. They cannot erase their account while the block stands: `eraseAccount` answers 403 `person_blocked`, before anything is touched. The same call works after the lift.

## What a block stops that is already going

- **Running jobs.** `blockPerson` cancels every queued, working or verifying job of the person, the way their own Stop does. A `cancel` input goes through the log and the commit, so the log, the agent's stop request and the state follow the usual path. A thread that waits for the person (`blocked`) runs nothing and stays as it is. If the sweep fails for a thread, the call fails but the block stands. Call `blockPerson` again: it repeats the sweep, and answers 409 `already_blocked` once the sweep is done.
- **Schedules the orchestrator keeps.** While the owner is blocked, a due schedule is not fired and not claimed. It stays armed; nothing is paused or deleted. A slot that came due **while the owner was blocked is not fired late**. The first pass after the lift moves the schedule to its next slot and sends nothing; `lastFired` stays as it was. A slot that came due before the block began fires once, late, as any late firing does. A one-time (`at`) schedule whose instant fell in a block is stopped as `missed`, without firing. A person who holds `admin` now is never held. The firing judges the roles the schedule has at that moment. These are the roles it was made with, cut to the roles the person was last seen with. A person who lost `admin` is held. `listSchedules` and `getSchedule` show `pausedByBlock: true` on each `active` schedule of a person who is blocked now, and the web page says the schedule is held.
- **Schedules an agent keeps** (`source: "agent"`). If the agent's card declares `pause`, the orchestrator pauses the person's schedules at the agent on the block. It resumes them on the lift (a draft amendment of [`schedules/v1`](schedules-v1/pause.md)). A resumed schedule fires from its next slot and never for one it missed. On each pass the schedule worker checks the agent's own list and repeats a call that failed. An agent that does not declare `pause` still fires. The orchestrator records no firing in the person's thread while the block stands. It records none whose due time fell inside a block, even after the lift. A firing that was due before the block, and is still inside the look-back window, is recorded after the lift.

The refusal is one fixed sentence. The reason an operator gave is for the operators and is never shown to the person.

A store that cannot answer refuses the person too (503 `kill_switch_unavailable`). The check never lets someone through because it could not look.

## Who can switch it, and who is stopped

| Procedure | Who | Does |
|---|---|---|
| `blockPerson` | `admin` | Stops one person. Body: `person` (their key, normally the e-mail) and `reason`. Answers 204. |
| `unblockPerson` | `admin` | Lifts the standing block. Body: `person` and `reason`. Answers 204. |
| `listBlocks` | `admin` | The newest 500 blocks, standing and lifted. |

The person's key is in the body, never in the path. `reason` is 1 to 500 characters.

- **An operator is never stopped.** A person whose roles hold `admin` passes the check, whatever blocks name them. That keeps the operators from locking each other out. No sequence of calls leaves a deployment with no operator who can start work, list or lift a block. To stop an operator, take the role away at the identity provider.
- **No self-block.** An operator who names their own key gets 400.
- **Remove the section** and the switch is off again, with every block kept in the store.

## The record

Every switch is a row. It keeps the person, the operator who blocked, when and why. A lift adds the operator who lifted, when and why. A lift deletes nothing. A person has at most one standing block (409 `already_blocked`). Blocking them again after a lift writes a new row.

Erasing an account (after the lift) deletes the rows that name the person as the one stopped. Rows where the person was the operator stay: they record an operator's act.

## What it does not do

- It does not end the sign-in provider's session.
- It does not stop a person who signs up again with another e-mail.
- It does not stop an agent that does not declare `pause` from running the schedules it keeps; see above.
- A message accepted a moment before the block can still start its job after the sweep has read the person's threads. The next message is refused.

## Problems

| Status | Code | When |
|---|---|---|
| 403 | `person_blocked` | A person with a standing block starts a thread, sends a message, forks, imports a thread or erases their account. |
| 403 | `forbidden` | A caller without `admin` switches or lists. |
| 404 | `kill_switch_disabled` | The deployment has no `killSwitch` section. |
| 404 | (none) | `unblockPerson` for a person with no standing block. |
| 409 | `already_blocked` | `blockPerson` for a person who has a standing block. |
| 503 | `kill_switch_unavailable` | The store cannot be reached. `Retry-After: 5`. |

The refusal sentence is the same for every call: `this account is blocked; ask the operator of this deployment`.

The procedures are in [`chat.cstack`](../../orchestrator/schema/chat/blocks.cstack) and listed in [the reference](reference.md).
