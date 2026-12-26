# Shared projects: the memory

Part of [Shared projects (v1)](../shared-projects-v1.md). Agents keep a project's memory, not the orchestrator. It tells them which project a message is for, and has them forget a project that is deleted.

```mermaid
sequenceDiagram
    accTitle: Who tells an agent of a project
    participant P as Person
    participant O as Orchestrator
    participant A as Agent
    P->>O: a message in a chat of the project
    O->>A: read the live card
    alt the card says project true
        O->>A: the message, with a signed project claim
        A->>A: use the project's memory, or none
    else it does not
        O->>A: the message, with no person named
        A->>A: no memory of a person
    end
    P->>O: deleteProject
    O->>O: erase the chats
    O->>A: forgetAll, signed for the owner
    alt an agent cannot be asked
        A--xO: no answer
        O-->>P: 503, the project stays
    else every agent forgot
        A-->>O: how many entries went
        O-->>P: deleted
    end
```

```mermaid
stateDiagram-v2
    accTitle: A project's memory
    [*] --> None
    None --> Written: a run in a chat everyone reads learned something
    Written --> Written: a run in an only_me chat reads, and adds nothing
    None --> Gone: the owner deletes the project
    Written --> Written: `learning` is off, a run reads and adds nothing
    Written --> Asked: the owner deletes the project
    Asked --> Written: an agent cannot be asked, the project stays
    Asked --> Gone: every agent forgot it
    Gone --> [*]
```

## What a run may do

The [`project` claim](../person-v1/project.md) says it, read from the project at each send.

| The chat | `memory` |
|---|---|
| A team works in it, it was made with an agent of the project, or `chatMemory` is on, and `everyone` reads it | `write` |
| The same, and `learning` is off in the project | `read` |
| The same, and one person reads it | `read` |
| Any other | left out: the run has no memory |

- The claim names the person whose message the agent answers, with their role now. A helper session has the person of the chat that started it.
- The owner and managers set `chatMemory` and `learning` with `updateProject`. `learning` starts on. Switched off, it counts from the next message, and what the memory holds stays.
- A person who is out of the project is named to no agent.
- No linked account of the person is named in a project.

## Reading

Every person in the project reads what its agents learned, with [the lessons calls](../memory-v1/lessons.md) and `place=project`. The agent decides who may delete: a member only what came from their own runs, the owner and managers anything.

An outside tool reads it with an [API key](../api-keys.md#memory) of a person in the project, whose scope is `memory.read:project/<id>`. Every other call about a project stays closed to a key.

## Deleting

The orchestrator asks every agent the registry lists, after the chats are gone and before the project is. It does the same when the owner erases their account. Asking twice is harmless.

It sends `{"op": "forgetAll", "place": {"kind": "project", "id": "<id>"}}` under `https://agents.vymalo.com/a2a/extensions/memory/v1`, with an [assertion](../person-v1/assertion.md) whose role is `owner`. The answer is a completed task with an artifact `memory` that holds `{"forgotten": <number>}`.

An agent is asked only when its live card says both:

- `project: true` under `identity/v1`. Any other agent never learned of a project.
- `forgetAll` in `params.ops` under `memory/v1`. An agent without it is passed over with a warning in the log: what it keeps stays. Have every agent with a memory offer it.

An agent that cannot be reached answers 503 with its id, and the project stays. Take an agent that is gone for good off the list. An agent the deployment makes for each project keeps its own memory until it is removed.
