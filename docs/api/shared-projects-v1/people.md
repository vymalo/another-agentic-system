# Shared projects: people and invitations

Part of [Shared projects (v1)](../shared-projects-v1.md).

| Who | May |
|---|---|
| A member | Read and write the chats everyone reads, start chats, add agents, teams and documents, remove their own, leave |
| A manager | Also change the name and settings, invite people, remove a member, remove any agent or document |
| The owner | Also make managers, sign the pledge, hand the project over, delete it |

- A project has one owner, and at most 50 people and open invitations together. A person owns at most 20 projects and is in at most 100.
- A person is named by a `personId`, which means something in that project only. No answer carries an e-mail address. People choose the name the others see.
- An [API key](../api-keys.md) can call none of these procedures (403).

## An invitation

- It is for one person, and it can be accepted for 7 days. Whoever holds the code first can accept it.
- The code starts with `pinv_`. The orchestrator keeps only its SHA-256 digest.
- `previewProjectInvitation` says what the project is before the person joins.
- No invitation goes out before the owner's first [pledge](pledge.md).
- The list never says who accepted. Revoking ends an open invitation, and `removeProjectPerson` ends a membership.

## When a person leaves or is removed

The orchestrator reads the people at every call and keeps no copy, so the person is refused at their next call. A run they started stops within a minute, and what they had waiting is not sent. Their words and documents stay, with their name. The [agents and teams](chats.md#agents-and-teams) they added leave with them. They still read their own `only_me` chats, and cannot write in them.

When a person deletes their account, the text of their messages goes ([what stays](chats.md#a-person-who-is-out)) and their name becomes "former member". An owner hands the project over first, or it is deleted with the account.

A [blocked](../kill-switch.md) person still reads, leaves and deletes their own project. Every other change answers 403 `person_blocked`.
