# Shared projects: the owner's pledge

Part of [Shared projects (v1)](../shared-projects-v1.md).

The work of a project counts for its owner, whoever asks. The owner agrees by a pledge: a statement their own device signs. It names the project, the owner, a limit a month, an optional limit per person, a revision and the time. The orchestrator checks its form, keeps it and hands it on. It signs none, so it alone cannot count work for an owner who did not agree.

```mermaid
stateDiagram-v2
    accTitle: The pledge of a project
    [*] --> no_pledge
    no_pledge --> active: putProjectPledge
    active --> active: a higher revision
    active --> limit_reached: the month's limit is used
    active --> allowance_spent: the owner's own allowance is used
    limit_reached --> active: a higher limit, or a new month
    allowance_spent --> active: the owner has allowance again
    active --> no_pledge: a limit of zero
```

- **Everything counts:** the chats of both kinds, the line, and reading documents.
- **The highest revision wins.** An older statement is refused with 409 `stale_revision`, so a former limit cannot come back.
- **While the project is paused** (`Project.paused`), a message waits. The writer's signature is good for 24 hours. After that the writer sends it again.
- **A limit that is reached stops a run where it is.** The run goes on by itself later: [chats](chats.md#a-run-that-a-limit-stops). `Project.paused` then says `limit_reached` or `allowance_spent`. That is what a run met last, and it is not said longer than a few minutes after the next try.
- **`getProjectUsage`** shows the owner an amount per person. It never says in which chat. Anybody else sees their own amount, and neither the total nor the limit. The month is a UTC month, this one when none is named. It holds only what the present owner pays for, in the pledge's present currency. What a former owner paid is not in it. A person who left stays in the list when they used something. The amount of a person whose account is erased counts in the total alone.

## The statement

It is the envelope of a [signed prompt](../agui/props/signature.md) with another payload. The payload is a deterministic CBOR array of seven members, integers in their shortest form:

| Member | Value |
|---|---|
| 1 | the text `project-pledge/v1` |
| 2 | the project's id, 36 characters |
| 3 | the owner's `personId` in it, 36 characters |
| 4 | the revision, an unsigned integer |
| 5 | the limit a month, in millionths of the currency's unit. 0 ends the pledge |
| 6 | the limit per person a month, in millionths. 0 for none |
| 7 | the currency, three capital letters |

- It is accepted for 300 seconds after its `iat`, and at most 60 seconds ahead of it.
- The revision is at least 1, and higher than every one signed for the project, by its former owners too. Use the time in seconds, or the last revision plus one when that is higher. A revision more than 60 seconds ahead of the statement's own time is a 422 `bad_statement`. The next owner could not go above it.
- The orchestrator checks no signature. The model gateway does, before it counts anything for the owner.
- With [`projects.gateway`](../config/people/projects.md) the orchestrator shows the gateway a statement before it keeps it. One that the gateway refuses is 422 `bad_statement` and is not kept. While the gateway cannot be reached the statement is kept: it goes with every call, and the gateway checks it there. A limit of zero is kept whatever the gateway says, so an owner can always stop paying.

```mermaid
sequenceDiagram
    accTitle: A pledge is checked before it is kept
    participant A as The owner's app
    participant O as Orchestrator
    participant G as Model gateway
    A->>O: putProjectPledge {statement}
    O->>O: the caller owns the project, the form, the revision
    O->>G: PUT /internal/projects/{id}/pledge {statement, ownerSubject}
    alt taken
        G-->>O: 204
        O-->>A: 200, kept
    else refused
        G-->>O: 422 or 409
        O-->>A: 422 bad_statement or 409 stale_revision
    else no answer
        O-->>A: 200, kept. The gateway checks it at the next call
    end
```

## Handing over

`offerProject` names one person of the project. Nothing changes until that person answers. To accept they send their own pledge, become the owner, and the former owner becomes a manager. If they decline, or the owner takes the offer back, all stays as it was.
