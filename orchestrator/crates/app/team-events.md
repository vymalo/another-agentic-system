# orch-app: team events (ADR 0074)

Shared readers get the ten team kinds inert.

- **`App::decide_handoff`** (`src/app/handoffs.rs`) answers the hand-off that waits. It writes `TeamLedger::decide`'s events under `handoff-decided:<n>`, so a second answer, or a timer that decided first, is 409 `stale_handoff`. Another person's thread is 404; a thread with no team 422 `not_team_thread`. No note is logged (`tests/handoffs.rs`).
- **`App::end_team_turn`** (`src/app/team_turns.rs`) is the dispatcher's, with no requester. It replays the log, takes the events from `TeamLedger::end_turn` and writes them under `team-turn:<member>:<turn>`, with an `auto`'s `turn_started` and the last fan-out member's `fan_in`. It holds only if the thread has not moved (`tests/team_turns.rs`). Timers are inbox rows armed in that commit.
- **`App::fire_handoff_timer`** writes `handoff_decided` under `handoff-decided:<n>` only if the hand-off still waits, with the members' `turn_started` when it sends on. `App::routed_team_turns` lists those turns with their text (`tests/handoff_timers.rs`).
- **Checkpoints** (`src/app/checkpoints.rs`): `ask_checkpoint` is the `checkpoint` tool's write. `checkpoint_offered` says whether it is listed. `decide_checkpoint` is the owner's answer, 409 `no_pending_checkpoint` or `stale_checkpoint` when nothing waits. No reason is logged (`tests/checkpoints.rs`).
- **`src/app/read_thread.rs`:** `read_thread` (read only), `read_thread_summary` (a kept range, else the `description` model, counted as a small job), `read_thread_offered`.
- **`App::add_team_member`, `App::remove_team_member`** (`src/app/team_members.rs`) are the owner's: one `team_member_added` or `team_member_removed`, written under `member-added:<name>:<version>` only if the thread has not moved since the log was read. **`App::team_roster`** folds the roster for a thread nobody streamed (`tests/team_members.rs` of `orch-api`).
