# Schedules: following the person, the erase window

Part of [stopping](schedule-stopping.md).

## A schedule follows the person (S5)

- A person-made schedule fires as the roles of its ceiling (`Schedule::roles`) that the person holds now: `person_principal` intersects it with `fresh_person_roles`. A person not seen within `auth.followRoles.maxAgeHours` holds the firing (`roles_stale`). Without `PersonRolesSettings` the ceiling is it.
- `firing_standing` then asks the kill switch about the principal as read now: a person who lost `admin` is held.
- `erase_account` calls `stop_schedules_of_person` (`stop_all_of`, `person_erased`) before revoking or erasing anything.
- The reaper (`reap_stopped_agent_schedules`), at the start of `import_agent_firings`, deletes the agent's copy of each stopped agent-kept schedule (`stopped_agent_schedules`, `mark_agent_copy_deleted`, migration `0078`). Test: `tests/schedule_following.rs`.

## The erase window

`claim_schedule` marks the firing in flight (migration `0083`, one `schedule_firings` row per firing, a 45 s lease) in the claim's statement. `fire_due_schedules` ends its own mark with `end_firing` whatever the outcome. A success also clears `lastRefusal`. `stop_schedules_of_person` reads `firings_in_flight` after the stop and, while one is left, refuses with `AccountRefusal::Busy`. A firing claimed before the stop writes its thread before the erase erases threads. A held `at` schedule over 24 h late stops as `missed` (`spend_unfired`, core `too_late_to_fire`), and so does an `at` slot in a block (`skip_schedule`). An agent-kept schedule (`import_agent_firings`) has no claim: it sets the mark with `begin_firing` and ends it with `end_firing`.
