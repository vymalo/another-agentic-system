# The kill switch in the application

This page is part of the [`orch-app` README](README.md).

## What it does

`AppConfig.kill_switch` (`KillSwitchSettings`, `src/app/blocks.rs`) is `None` by default: no store is read and no answer changes. Set, `check_block` runs first, next to `check_signup` and `check_allowance`, where a thread is created, a message is sent or a fork is made. A person with a standing block gets 403 `person_blocked`, unless their roles hold `admin`. A store that cannot answer is 503 (fail closed). `block_person`, `unblock_person` and `list_blocks` need `admin`.

A fork is refused whether or not it starts an agent, because it makes a thread. Work already running is not stopped, and cancelling it is not refused. `erase_blocks_of` runs in the erasure of an account. [The contract](../../../docs/api/kill-switch.md) has the rest.

See also [limits](limits.md), which share the three places this check runs.
