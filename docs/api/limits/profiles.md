# Limits: profiles

Part of [Limits](../limits.md).

A profile is a named bundle of rules, such as `free` or `team`. An operator assigns one to a person. Its rules count at the person's level, so they win over a group, a role and the default. One profile per person. A profile the file no longer defines is ignored, and the person falls back to the levels below.

| Procedure | Who | Does |
|---|---|---|
| `assignProfile` | `admin` | Body: `person` (the key, normally the e-mail) and `profile`. Replaces the person's profile. 204. |
| `unassignProfile` | `admin` | Body: `person`. 204, or 404 for a person with no profile. |
| `listProfileAssignments` | `admin` | The profile names the file defines and the newest 500 assignments. |

The key is in the body, never the path. Erasing an account deletes the person's assignment. An assignment an operator made stays: it records an operator's act. The procedures are in [`profiles.cstack`](../../../orchestrator/schema/chat/profiles.cstack) and [the reference](../reference.md).
