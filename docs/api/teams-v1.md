# A person's team presets (v1)

- **Status:** contract for [ADR 0074](../architecture/09-architecture-decisions.md) (decision 13), slice T3c. *Verified*: the Rust API tests `teams.rs`, against [`chat.cstack`](../../orchestrator/schema/chat.cstack).
- **Covers:** the routes `listTeams`, `createTeam`, `getTeam`, `replaceTeam` and `deleteTeam` (`/api/teams`) and `teams` in `getConfig`.

A preset is a saved team, **its owner's alone**: nobody lists, reads, replaces or deletes another person's, and `admin` has no way in. A preset that is not the caller's is a 404. A thread a preset started keeps a copy, never a reference, so deleting a preset changes no conversation.

## More

- [Constants](teams-v1/constants.md) and [routes](teams-v1/routes.md)
- [A preset](teams-v1/preset.md), [its checks and revisions](teams-v1/checks.md)
- [The log and bindings of a team thread](teams-v1/log.md)
- [Answering a hand-off](teams-v1/answering.md), [and after it](teams-v1/after-answer.md)
- [What a member is told (the push)](teams-v1/push.md)
- Writing, timing and routing: [Hand-offs](team-handoffs-v1.md). Running turns: [dispatch](team-dispatch-v1.md). Pausing: [checkpoints](team-checkpoints-v1.md). Reading: [read_thread](team-reading-v1.md). Members in a client: [team frame](team-frame-v1.md). The web: [the web of a team](team-web-v1.md).
- Locally: [run a team chat](../guides/run-a-team-chat-locally.md).
