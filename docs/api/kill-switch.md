# The kill switch

An operator can stop one person from starting new work. It can be undone. Off by default: without a `killSwitch` section nothing changes.

The identity provider still owns sign-in. The switch sits after it. It decides whether a person who is signed in may start a thread, send a message or fork one.

## Turn it on

```yaml
killSwitch: {}      # the section has no key today; writing it turns the switch on
```

## What a block stops

A person with a standing block gets 403 `person_blocked` when they start a thread, send a message (an approval too) or fork. The check runs before anything is written and before any agent is asked. It sits next to the sign-up gate and the token allowance, and runs first. It reads the person's key from the authenticated credential, so no header or body of the request changes it.

A block stops **new work only**. A run that is already working finishes. The person can still read their own threads, cancel a run and erase their account.

The refusal is one fixed sentence. The reason an operator gave is for the operators and is never shown to the person.

A store that cannot answer refuses the person too (503 `kill_switch_unavailable`). The check never lets someone through because it could not look.

## Who can switch it, and who is stopped

| Procedure | Who | Does |
|---|---|---|
| `blockPerson` | `admin` | Stops one person. Body: `person` (their key, normally the e-mail) and `reason`. Answers 204. |
| `unblockPerson` | `admin` | Lifts the standing block. Body: `person` and `reason`. Answers 204. |
| `listBlocks` | `admin` | The newest 500 blocks, standing and lifted. |

The person's key is in the body, never in the path. `reason` is 1 to 500 characters.

- **An operator is never stopped.** A person whose roles hold `admin` passes the check, whatever blocks name them. That keeps the operators from locking each other out: no sequence of calls leaves a deployment with no operator who can start work, list or lift a block. To stop an operator, take the role away at the identity provider.
- **No self-block.** An operator who names their own key gets 400.
- **Remove the section** and the switch is off again, with every block kept in the store.

## The record

Every switch is a row. It keeps the person, the operator who blocked, when and why. A lift adds the operator who lifted, when and why. A lift deletes nothing. A person has at most one standing block (409 `already_blocked`). Blocking them again after a lift writes a new row.

Erasing an account deletes the rows that name the person as the one stopped. Rows where the person was the operator stay: they record an operator's act.

## What it does not do

- It does not stop a run that is already working. The sign-in provider's session also stays. The owner has not decided this yet; the draft decision in the pull request says why this is the default.
- It does not stop a person who signs up again with another e-mail.
- Scheduled runs that an agent already holds keep firing. Creating a new schedule is a new thread and is refused.

## Problems

| Status | Code | When |
|---|---|---|
| 403 | `person_blocked` | A person with a standing block starts a thread, sends a message or forks. |
| 403 | `forbidden` | A caller without `admin` switches or lists. |
| 404 | `kill_switch_disabled` | The deployment has no `killSwitch` section. |
| 404 | (none) | `unblockPerson` for a person with no standing block. |
| 409 | `already_blocked` | `blockPerson` for a person who has a standing block. |
| 503 | `kill_switch_unavailable` | The store cannot be reached. `Retry-After: 5`. |

The procedures are in [`chat.cstack`](../../orchestrator/schema/chat/blocks.cstack) and listed in [the reference](reference.md).
