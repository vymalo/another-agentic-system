# Hand-offs of a team (v1)

- **Status:** contract for [ADR 0074](../architecture/09-architecture-decisions.md), slice T3d. *Unverified*: the dispatcher that starts the turns (not wired yet).
- **Covers:** how a member's hand-off is written, how its timers decide it, and how an approved one routes. The person's answer is in [Teams](teams-v1/answering.md).

## Writing a hand-off

When a member's turn ends, the orchestrator writes it in one commit under the key `team-turn:<member>:<turn>` (`App::end_team_turn`). No route serves this: the dispatcher calls it. Notes and results live in the log only.

- **A turn in a fan-out** writes `turn_finished` with its `result` and any `handoff` it asked for. The request goes to the member that fans in, as part of the result. It is never proposed.
- **Any other completed turn** that called `hand_off`, or whose last line begins with `@member`, writes `turn_finished` then `handoff_proposed` (number, note, timer seconds). The tool wins over the line. The thread blocks. Under `auto` the system also writes `handoff_decided{auto}`.
- **Over `maxHandoffs`** the core writes `team_capped` and no proposal.
- **None is written** for a failed or stopped turn, a name that is no member, the member itself, or a note over 8 KiB. The floor is the person's.

**A hand-off carries no tier.** The receiving member runs at the thread's tier.

## More

- [The timers](team-handoffs-v1/timers.md)
- [Routing an approved hand-off](team-handoffs-v1/routing.md)
