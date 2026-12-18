# Skip a slot, pause and resume

This page is part of the [`orch-ports` README](README.md).

`PersonBlocks::blocks_of(person)` reads every block of one person, newest first. `Block::covers(at)` says whether the person was stopped at an instant: the block's instant is inside, the lift's is not. The schedule worker uses both to skip a slot that came due while the owner was blocked.

`ScheduleStore::skip_schedule(id, armed, next, at)` (default `Unsupported`) moves `next_due` on a compare and swap, like `claim_schedule`. It leaves `last_fired` alone, and with no `next` stops the schedule as `missed`. The kill switch uses it for a slot that came due while the owner was blocked. `ScheduleCall` has two new variants, `Pause` and `Resume`. `ScheduleAnswer` has `Paused` and `Resumed`. `AgentScheduleRecord` has `paused`. `AgentScheduleError` has `PauseNotOffered`. This breaks code that matches them or builds the record. `AgentCardInfo` has a new field `schedules_pause`: the card's `schedules/v1` entry declares `pause: true`. The in-memory `ScriptedAgent` plays it with `keep_schedules_with_pause` and `paused_schedule_ids`. The store testkit has the case `a_skip_moves_the_slot_on_and_keeps_the_last_firing`.
