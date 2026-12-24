# Kill switch: who switches it

Part of [the kill switch](../kill-switch.md).

| Procedure | Who | Does |
|---|---|---|
| `blockPerson` | `admin` | Stops one person. Body: `person` (the key, normally the e-mail) and `reason`. 204. |
| `unblockPerson` | `admin` | Lifts the standing block. Body: `person` and `reason`. 204. |
| `listBlocks` | `admin` | The newest 500 blocks, standing and lifted. |

[Safety stops](../safety-stops.md) list the runs an agent's host stopped, a reason to look at a person.

The key is in the body, never the path. `reason` is 1 to 500 characters. The procedures are in [`blocks.cstack`](../../../orchestrator/schema/chat/blocks.cstack) and [the reference](../reference.md).

- **An operator is never stopped.** A person whose roles hold `admin` passes the check, so operators cannot lock each other out. To stop one, take the role away at the identity provider.
- **No self-block.** An operator who names their own key gets 400.

## The record

Every switch is a row: the person, the operator who blocked, when and why. A lift adds the operator who lifted, when and why, and deletes nothing. A person has at most one standing block (409 `already_blocked`); blocking again after a lift writes a new row. Erasing an account deletes the rows naming the person as stopped; rows where they were the operator stay. Removing the section turns the switch off and keeps every block.

## What it does not do

- End the provider's session, or stop a new sign-up with another e-mail.
- Stop an agent without `pause` from running its own schedules.
- Stop a message accepted just before the block from starting its job after the sweep read the threads. The next message is refused.
