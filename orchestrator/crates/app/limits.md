# Limits in the application

This page is part of the [`orch-app` README](README.md) (reached from [the kill switch](kill-switch.md)).

## What it does

`AppConfig.limits` (`LimitsSettings`, `src/app/limits.rs`) is `None` by default: nobody is limited, no store is read and no answer changes. Set, the checks run where a thread is created, a message is sent or a fork is made. The order is `check_block`, `check_signup`, then the limits.

- `check_allowance` reads the `tokens` rules, before work that starts an agent.
- `check_message_limit` reads the `messages` rules, before a message is written.
- `runs_limit` gives the commit of a job its `runsAtOnce` rule. The store admits under the person's lock, so nothing is read first.

`LimitTable::effective` of `orch-ports` picks the rules that hold for the person. The most specific level wins. The person's assigned profile counts at the person's level. A meter (`Meter` of `orch-ports`) reads one resource. `onExceed` says what an excess is: `refuse`, `queue` (the existing admission wait) or `pause` (429 until the window turns).

`assign_profile`, `unassign_profile` and `list_profile_assignments` need `admin`. A store that cannot answer refuses (503, fail closed). `erase_profile_of` runs in the erasure of an account. [The contract](../../../docs/api/limits.md) has the rest.
