# The kill switch in the application

This page is part of the [`orch-app` README](README.md).

## What it does

`AppConfig.kill_switch` (`KillSwitchSettings`, `src/app/blocks.rs`) is `None` by default: no store is read and no answer changes. Set, `check_block` runs first, next to `check_signup` and `check_allowance`, where a thread is created, a message is sent or a fork is made. A person with a standing block gets 403 `person_blocked`, unless their roles hold `admin`. A store that cannot answer is 503 (fail closed). `block_person`, `unblock_person` and `list_blocks` need `admin`. `tests/blocks.rs` covers the stop of jobs, the schedules, the erasure and the admin exemption.

A fork is refused whether or not it starts an agent, because it makes a thread. Cancelling a run is not refused.

`block_person` also stops what runs. `stop_jobs_of` sends `Input::Cancel` through `apply` for each queued, working or verifying thread of the person, as their own Stop does. Archived and child threads count. It also runs on the repeat that answers `already_blocked`, so a half-done sweep can finish. `fire_due_schedules` asks `is_blocked_now` before it claims a schedule and skips a blocked owner, so the schedule stays armed and fires once after the lift. `import_agent_firings` records nothing for a blocked owner. The roles the schedule has now decide whether the owner is an `admin`. For a person-made schedule these are the ceiling kept with it, cut to the roles the person was last seen with (`firing_standing`). For a key they are the key's roles. `erase_account` runs `check_block` after the account and confirmation checks, before it revokes anything. A blocked person gets 403 `person_blocked`. `erase_blocks_of` runs in the erasure that follows a lift. [The contract](../../../docs/api/kill-switch.md) has the rest.

See also [limits](limits.md), which share the three places this check runs.
