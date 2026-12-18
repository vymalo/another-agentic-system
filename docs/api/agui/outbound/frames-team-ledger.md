# Frames: the team ledger

| Log event | Context | Frames |
|---|---|---|
| `team_formed{lead, members, maxHandoffs?, handoffApproval?, checkpoints?}`, `team_member_added{member}`, `team_member_removed{name}`, `turn_started{member}`, `turn_finished{member, outcome, result?, handoff?}`, `fan_in{member}`, `team_capped{refused}` | a team thread's log, written by the core's ledger. `handoff_proposed` and the end of a turn are written when a member's turn ends; `turn_started` and `fan_in` when a hand-off is routed; the rest, nothing logs yet | `team_formed`, `team_member_added` and `team_member_removed` say the `vymalo.team` card (`replace:true`, id `team`, the whole member list). A turn's `SUBAGENT_STARTED` and its text messages carry `vymalo.member`. The rest: **no frame**. The owner's alone: a reader of a shared thread sees them inert ([the members of a team thread](../../team-frame-v1.md)) |
