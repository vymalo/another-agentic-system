# The kill switch in the application

Part of the [`orch-app` README](README.md). Contract: [kill-switch](../../../docs/api/kill-switch.md). See also [limits](limits.md), which share the three places the check runs.

`AppConfig.kill_switch` (`KillSwitchSettings`, `src/app/blocks.rs`) is `None` by default: no store is read and no answer changes. When set, `check_block` runs first, next to `check_signup` and `check_allowance`, where a thread is created, a message sent or a fork made.

- A person with a standing block gets 403 `person_blocked`, unless their roles hold `admin`. A store that cannot answer is 503 (fail closed). `block_person`, `unblock_person` and `list_blocks` need `person.block` or `admin`, and refuse a caller who is blocked.
- A fork is refused whether or not it starts an agent, because it makes a thread. Cancelling a run is not refused.
- `erase_account` runs `check_block` after the account and confirmation checks, before it revokes anything: 403 `person_blocked`. `erase_blocks_of` runs in the erasure that follows a lift.
- `block_person` also stops what runs. `stop_jobs_of` sends `Input::Cancel` through `apply` for each queued, working or verifying thread of the person (archived and child threads count), as their own Stop does. It runs on the `already_blocked` repeat too, so a half-done sweep can finish.
- `block_person_for_service` and `unblock_person_for_service` do the same for the one service the internal listener lets in ([contract](../../../docs/api/kill-switch/service.md)). They ask no role, and a repeat answers `false`.

Tests: `tests/blocks.rs` (the stop of jobs, schedules, erasure, the admin exemption). Schedules: [kill switch and schedules](kill-switch-schedules.md).
