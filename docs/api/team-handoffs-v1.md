# Hand-offs of a team (v1)

- **Status:** contract written 2026-12-13 for [ADR 0074](../architecture/09-architecture-decisions.md), slice T3d. It describes what the orchestrator does. *Unverified*: a dispatcher that starts the turns (it is not wired yet), and the Postgres store behind it in a deployed stack. *Verified 2026-12-13*: the in-memory tests of `orch-core` and `orch-app`.
- **What it covers:** how a member's hand-off is written, how its timers decide it, and how an approved one routes. The person's answer is in [Teams](teams-v1.md#answering-a-hand-off).
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

## Writing a hand-off

When a member's turn ends, the orchestrator writes it in one commit under the key `team-turn:<member>:<turn>` (`App::end_team_turn`). No route serves this: the dispatcher calls it, never a person. Notes and results live in the log, in no other table.

- **A turn in a fan-out** writes `turn_finished` with its `result` and any `handoff` it asked for. That request is told to the member that fans in, as part of the result. It is never proposed.
- **Any other completed turn** that called `hand_off`, or whose last line begins with `@member`, writes `turn_finished` and then `handoff_proposed`. The event holds the number, the note and the timers' seconds. The tool wins over the line. The thread blocks. Under `auto` the system also writes `handoff_decided{auto}`.
- **Over `maxHandoffs`** the core writes `team_capped` and no proposal.
- **No hand-off** is written for a failed or stopped turn. None is written for a name that is no member, for the member itself, or for a note over 8 KiB. The floor is the person's.
- **A turn that does not run** writes nothing: a turn that ended, or was written already, is 409 `turn_not_running` inside the orchestrator.

The count starts again at each `user_message`. A person's own fan-out is not in the log, so the writer does not know it.

**A hand-off carries no tier.** Neither the event nor the writer's input has a field for one, so the member that receives it runs at the tier the thread has.

## The timers of a hand-off

The commit that writes `handoff_proposed` arms its timers as inbox rows: `HandoffExpiry` `expiresAfter` seconds out, and `HandoffAuto` `autoAfter` seconds out when the preset says `after`. Under `auto` the proposal is decided in the same commit, so none is armed.

**The log decides; a timer is only a wake-up.** It holds a proposal number. When it fires, the orchestrator replays the team's log and asks whether that proposal still waits.

- **It waits.** The system writes `handoff_decided{auto}` or `{expired}` under the key `handoff-decided:<n>`, the key of a person's answer. An `auto` also routes; after an expiry the thread stays blocked and the floor is the person's.
- **It does not wait.** The person answered, the other timer decided, a message of the person ended it, or a later proposal replaced it. The timer is stale: its row is finished and nothing is written.

So a person's answer cancels both timers, and two replicas, a restart or a redelivery write one decision. The expiry is 30 minutes; the key `teams.approvalExpiry` is not built.

## Routing an approved hand-off

A decision that **sends the hand-off on** is `approve`, `edit`, `redirect`, the system's `auto` (under the preset's `auto` or an `after` timer). It writes, in the same commit as its `handoff_decided`, one `turn_started` for each member the hand-off goes to. A `stop`, an `expired`, a redirect over the cap and a decision with nothing waiting write none, and the floor is the person's.

- **The note.** The member is told the person's edit, else the member's own note. A redirect keeps the member's note.
- **The fan-in.** When the last member of a fan-out ends, its commit also writes `fan_in` for the member that fanned out. That member is told the results of the members that ran, each labelled and cut at 16 KiB, with any hand-off a member asked for. It is data from teammates, never an order.
- **The thread.** A thread that the hand-off blocked works again. One blocked for another reason (a held check, a tool call that waits) stays blocked.
- **The log decides, once.** The write holds only if no one committed since the log was read, so a message of the person that came first is never routed over: the answer or the timer reads the log again and finds nothing waiting. A proposal routes at most once, whatever the order of answers, timers and messages.
- **No tier, no grant.** A turn started by a route holds a member, a number and a note. The member runs at the tier the thread has, with its own agent's scopes, and a member is told only what the log of this thread wrote for it.

`App::routed_team_turns` reads the log and answers the turns a route started that have not ended, each with the text its member is told. The dispatcher starts them; that wiring, and the call of `end_team_turn` when a member's turn ends, are **not built yet**.
