# Team events and the writer (ADR 0074)

A team thread's log has ten kinds: `team_formed`, `team_member_added`, `team_member_removed`, `turn_started`, `turn_finished`, `handoff_proposed`, `handoff_decided`, `fan_in`, `team_capped`, `team_checkpoint`.

- `TeamEvent::into_body` and `from_body` map the ledger's event to the log body. Payload types (`TeamFormedData` and nine more) are held to each variant's JSON by a test.
- `TeamLedger::replay_log` rebuilds a ledger from a thread's events and skips other kinds. It reads neither the preset's settings nor a person's message; `replay_for_writing` does (`team_formed` may carry `maxHandoffs`, `handoffApproval`; each `user_message` is `person_spoke`).

## The person's decision

`TeamLedger::decide(proposal, decision)` returns what the log gains when the person answers the waiting hand-off. A `handoff_decided` and, when a redirect passes the cap, a `team_capped`. It changes nothing itself. It refuses a number that is not the waiting one (`DecideRefusal::Stale`) and a decision when nothing waits. It also refuses `auto` and `expired`, which a timer writes, a blank or over-long edit, and a bad redirect.

`Input::TeamDecided` appends the events in any thread state. `handoff_proposed` carries its `proposal` number, the member's `note` and the timers' seconds (`TeamLedger::proposed_body`).

The writer: [`end_turn`](team-writer.md).
