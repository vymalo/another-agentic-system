# The team writer (ADR 0074)

`TeamLedger::end_turn(TurnEnd)` answers a `WrittenTurn`: events to append in order, the command the fold asked for, the `HandoffFate`, and whether a hand-off waits.

- A turn in a fan-out writes `result` and `handoff` in `turn_finished` and proposes nothing.
- Another completed turn that hands off writes `handoff_proposed` (and `handoff_decided` under `auto`); over the cap, `team_capped`.
- A turn that does not run is `TurnRefusal::NotRunning`.
- `routed_note` is the note a hand-off goes with (the person's edit, else the member's); `member_results` are a fan-in member's inputs.
- `Input::TeamTurnEnded` appends in any state, blocks a queued or working thread when a hand-off waits, and arms `Timer::HandoffAuto` and `Timer::HandoffExpiry` from the `handoff_proposed` (none under `auto`). `Input::TeamTimed` appends the `handoff_decided` that `TeamLedger::due` gave a timer, as the system.
- No type holds a tier. Tests: `tests/team_writer.rs`, `tests/team_timers.rs`.
