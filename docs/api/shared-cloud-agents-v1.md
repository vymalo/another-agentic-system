---
sidebarTitle: "Shared Kombis (v1)"
---

# Shared Kombis (v1): invitations and members

The creator of a Kombi (a cloud agent) invites people to use it. A person who accepts is a member until the creator revokes the invitation. Nobody else can use the Kombi, administrators included. It is on wherever [`cloudAgents`](config/platform/cloud-agents.md) is.

## The calls

Every call takes a signed-in person. None needs a role. An [API key](api-keys.md) cannot make, list, revoke or accept an invitation (403): a membership outlives the key.

| Procedure | Who | What it does |
|---|---|---|
| `createCloudAgentInvitation` | the creator | Makes an invitation. The answer shows its `code` once. |
| `listCloudAgentInvitations` | the creator | Lists each invitation with its `label` and `state`: `open`, `accepted` or `expired`. It never says who accepted. |
| `revokeCloudAgentInvitation` | the creator | Ends the invitation and the membership it made. |
| `acceptCloudAgentInvitation` | the invited person | Makes them a member and answers the Kombi. |
| `listSharedCloudAgents` | a member | Lists the Kombis other people share with them. |
| `getCloudAgentAccess` | anyone | Answers `owner` or `member`, or 404 `cloud_agent_not_found`. |

## An invitation

- Only a Kombi of the kind `folder` can be shared. A `coder` pushes with its creator's GitHub App for whoever asks, so an invited person could change the creator's repositories.
- It is for one person. Whoever holds the code first can accept it, so the creator sends it to one person.
- It can be accepted for 7 days. A membership does not expire.
- The code starts with `kinv_`. The orchestrator keeps only its SHA-256 digest.
- The `label` is the creator's own note, one line of at most 80 characters. A member never sees it.
- A Kombi has at most 50 open and accepted invitations.
- Deleting the Kombi ends every invitation and membership. Deleting an account ends that person's memberships.

```mermaid
stateDiagram-v2
    accTitle: The states of an invitation
    [*] --> open: createCloudAgentInvitation
    open --> accepted: acceptCloudAgentInvitation
    open --> expired: 7 days pass
    open --> [*]: revoked
    accepted --> [*]: revoked
    expired --> [*]: the next invitation is made
```

## What a member can do

A member uses the Kombi like any agent, in threads of their own. The creator cannot read those threads.

A member sees the title, the description, the role, and each skill's name and description. They do not see the instructions, the model, the tool servers or a skill's text. They cannot change, delete or share the Kombi.

A shared assistant is not in `listAgents`. The app finds it in `listSharedCloudAgents` and opens it with [`openMainThread`](main-thread-v1.md).

A Kombi on the creator's [own model key](config/platform/own-keys.md) runs for the creator only. A member's message to it is refused.

## When an invitation is revoked

The orchestrator reads the members at each call and keeps no copy. The person is out at their next call: the Kombi leaves their lists, and a message to it is refused. What they had waiting is not sent: a message a limit holds, a turn of a [team](teams-v1.md), a question from another agent. A schedule the Kombi keeps for them ends as `permission_lost`. They still read the threads they had. A task that has started goes on to its end.

## For a service that keeps data for a Kombi

A service such as a document search calls `getCloudAgentAccess` with the person's own credential. It serves the person only when the answer is `owner` or `member`.

```mermaid
sequenceDiagram
    accTitle: A service asks who may use a Kombi
    participant P as Person
    participant S as Service
    participant O as Orchestrator
    P->>S: a request about the Kombi
    S->>O: getCloudAgentAccess(id), as the person
    alt the creator or a member
        O-->>S: role
        S-->>P: the answer
    else anybody else
        O-->>S: 404 cloud_agent_not_found
        S-->>P: refused
    end
```

## Refusals

| Status | Code | When |
|---|---|---|
| 404 | `cloud_agents_off` | the deployment has no `cloudAgents` |
| 404 | `cloud_agent_not_found` | the caller is neither the creator nor a member, or a member asks what only the creator may |
| 404 | `cloud_agent_invitation_not_found` | the code is unknown, expired, revoked or taken, or is the creator's own; or no such invitation |
| 409 | `cloud_agent_invitation_limit` | the Kombi has 50 open and accepted invitations |
| 409 | `cloud_agent_not_shareable` | the Kombi is a coder |
| 422 | `cloud_agent_invalid` | the `label` is too long or holds a control character |
