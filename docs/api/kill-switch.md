# The kill switch

An operator can stop one person: no new work, no running jobs, no schedules, no account erasure. It can be undone. Off by default: without a `killSwitch` section nothing changes. The identity provider owns sign-in; the switch sits after it.

## Turn it on

```yaml
killSwitch: {}      # no key today; writing the section turns it on
```

## What a block stops

A person with a standing block gets 403 `person_blocked` when they start a thread, fork one or send a message (an approval too). Sending a team's hand-off on is refused the same way. The check runs first, before the sign-up gate and the token allowance, before anything is written and before any agent is asked. It reads the person's key from the authenticated credential, so nothing in the request changes it.

They can still read their own threads and cancel a run. They cannot erase their account while the block stands: `eraseAccount` answers 403 `person_blocked` before touching anything, and works after the lift. The refusal is one fixed sentence (`this account is blocked; ask the operator of this deployment`); the operator's reason is never shown.

A store that cannot answer refuses the person too (503 `kill_switch_unavailable`). The check never lets someone through unchecked.

## Parts

- [What is already going](kill-switch/running.md): running jobs, and the schedules the orchestrator keeps.
- [Schedules an agent keeps](kill-switch/agent-schedules.md).
- [Who switches it](kill-switch/operators.md): procedures, the record, what it does not do.
- [A block asked by a service](kill-switch/service.md).
- [Problems](kill-switch/problems.md).
