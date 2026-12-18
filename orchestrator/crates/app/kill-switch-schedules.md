# The kill switch and schedules

Part of [the kill switch](kill-switch.md).

- `fire_due_schedules` holds a blocked owner before it claims (`firing_standing`): the schedule stays armed and `lastRefusal` is `blocked`. It then asks `slot_was_blocked`, which reads the person's blocks (`blocks_of`, `Block::covers`). A slot that came due while the owner was blocked is **not fired late**: `skip_schedule` arms the next slot after now and leaves `last_fired`. A one-time schedule has no next slot: it stops as `missed`.
- `block_person` and `unblock_person` call `reconcile_pauses_of`; `import_agent_firings` calls `reconcile_pauses` first on every pass. For an agent whose live card declares `pause` (`AgentCardInfo::schedules_pause`), the agent's `list` says which of the caller's schedules are paused. The orchestrator pauses those of a blocked owner and resumes the rest, so a failed call is repeated.
- `import_agent_firings` records nothing for a blocked owner, and no firing whose due time fell inside a block. That covers an agent without `pause` too.
- The roles the schedule has now decide whether the owner is an `admin`. For a person-made schedule, the ceiling kept with it cut to the roles the person was last seen with (`firing_standing`). For a key, the key's roles.
