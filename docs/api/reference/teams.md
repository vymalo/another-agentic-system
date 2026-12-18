# Teams

[Index](../reference.md).

A person's saved teams, and the answers to a team's hand-off and checkpoint.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listTeams` | query | Lists the person's saved teams. | `cursor?`: `String` | `TeamList` |
| `createTeam` | mutation | Saves a new team. | `body`: `TeamInput` | `Team` |
| `getTeam` | query | Reads one team. | `teamId`: `String` | `Team` |
| `replaceTeam` | mutation | Replaces a team with a new version of it. | `teamId`: `String`, `body`: `ReplaceTeamRequest` | `Team` |
| `deleteTeam` | mutation | Deletes a team. | `teamId`: `String`, `revision?`: `String` | `NoContent` (`{}`) |
| `decideHandoff` | mutation | Answers the hand-off that waits for the person: approve, edit, redirect or stop. | `threadId`: `String`, `proposal`: `Int`, `body`: `HandoffAnswer` | `HandoffDecided` |
| `decideCheckpoint` | mutation | Answers the checkpoint that waits for the person: continue. | `threadId`: `String`, `checkpoint`: `Int`, `body`: `CheckpointAnswer` | `CheckpointDecided` |
| `addTeamMember` | mutation | Adds a member to a team thread that runs (the owner only). | `threadId`: `String`, `body`: `TeamMemberInput` | `TeamRoster` |
| `removeTeamMember` | mutation | Takes a member off a team thread that runs (not the lead; two stay). | `threadId`: `String`, `name`: `String` | `TeamRoster` |
