# Schedules (v1): state fields

Part of [A person's schedules (v1)](../schedules-v1.md).

| Member | Meaning |
|---|---|
| `state` | `active` or `stopped`: never fires again ([stopping](stopping.md)) |
| `stoppedReason`, `stoppedAt` | Exactly when `stopped`: `key_gone`, `key_expired`, `permission_lost`, `person_erased`, `missed` |
| `lastRefusal`, `lastRefusalAt` | After a firing missed for a reason of the moment: `blocked`, `roles_stale`, `allowance`, `agent_unavailable`, `other`. Stays `active` |
| `pausedByBlock` | `true` while the kill switch holds the person: nothing is sent, and a time that came due in the block is not sent late |
