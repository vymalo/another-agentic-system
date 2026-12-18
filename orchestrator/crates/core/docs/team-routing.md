# Team routing and checkpoints (ADR 0074)

## Routing

- `TeamLedger::decide_and_route` and `due_and_route` add a `turn_started` for each member a sent-on hand-off goes to. The writer does so under `auto` and writes `fan_in` for the last fanned-out member.
- `Input::TeamDecided` and `TeamTimed` move a thread the hand-off blocked to `working`.
- `routed_turns` folds the log into turns a route started and not ended, each a `RoutedTask` with its note or fan-in results.
- A decision with no hand-off waiting routes nothing. `tests/team_routing.rs` holds it, with a property that a proposal routes at most once.

## Checkpoints

- `team_checkpoint` holds a `checkpoint` number and, in the person's answer, a `decision` (`TeamEvent::CheckpointDecided`).
- `end_turn` writes one for a completed turn outside a fan-out. The turn asks by its last `[checkpoint: …]` line or by the preset's "pause after" (`team_formed.checkpoints`), unless the `checkpoint` tool wrote it first (`TeamLedger::ask_checkpoint`).
- A checkpoint wins over a hand-off of the same turn (`HandoffFate::PausedByCheckpoint`): no proposal.
- `decide_checkpoint` is the person's answer. `Input::TeamCheckpointAsked` appends the tool's event; `Input::TeamDecided` moves a thread the checkpoint blocked to `done`. Test: `tests/team_checkpoint.rs`.
