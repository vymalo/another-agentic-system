# AG-UI binding: Outbound: log event → AG-UI (continued) (11 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `team_formed{lead, members, maxHandoffs?, handoffApproval?, checkpoints?}`, `team_member_added{member}`, `team_member_removed{name}`, `turn_started{member}`, `turn_finished{member, outcome, result?, handoff?}`, `fan_in{member}`, `team_capped{refused}` ([ADR 0074](../../../architecture/09-architecture-decisions.md)) | A team thread's log: the ledger of the core writes them. `handoff_proposed` and the end of a turn are written when a member's turn ends; `turn_started` and `fan_in` when a hand-off is routed; the rest, nothing logs yet | `team_formed`, `team_member_added` and `team_member_removed` say the `vymalo.team` card (`replace:true`, id `team`, the whole member list); a turn's `SUBAGENT_STARTED` and its text messages carry `vymalo.member`. The rest, **no frame**. See [the members of a team thread](../../team-frame-v1.md). The owner's alone: a reader of a shared thread sees them inert |
