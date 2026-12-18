# Team members and the settling text (ADR 0074)

One `vymalo.team` activity (`ACTIVITY_TEAM`, id `team`, `replace: true`, `{lead?, members, at}`) is said on `team_formed`, `team_member_added` and `team_member_removed`, from the pure fold `TeamRoster` of `orch-core`.

- A turn's `SUBAGENT_STARTED` and the agent's `TEXT_MESSAGE_START` carry `vymalo.member` (`MEMBER_KEY`) when the log says which member spoke. A reader of a shared thread gets neither.
- The text that settles a team is a `completed` status of the lead's agent, written when no turn runs: the orchestrator's words, one `TEXT_MESSAGE_START` named `orchestrator`, actor `system`, no subagent or member. The lead gets no `SUBAGENT_STARTED`. Test: `tests/team_frame.rs`.

The other eight kinds have no frame yet; each has its own match arm and the web slice adds them.
