# Memory: where agents learn

Part of [A person's memory (v1)](../memory-v1.md). An agent with a memory of its own keeps [lessons](lessons.md). The person says where it may add to them. The orchestrator tells the agent with each message, in a signed claim.

**Status:** built, off unless the deployment writes the `memory` section. Without it each call answers 404 `memory_disabled` and no claim is sent.

```mermaid
sequenceDiagram
    accTitle: A message says what the agent may do with its memory
    participant P as Person
    participant O as Orchestrator
    participant A as Agent
    P->>O: putMyLearning
    P->>O: a message
    O->>O: read the switches and the thread
    O->>A: read the live card
    alt the card says memory true under identity/v1
        O->>A: the message, with a signed memory claim
        A->>A: write, read or none
    else it does not
        O->>A: the message, with the person and no claim
        A->>A: its own settings decide
    end
```

```mermaid
stateDiagram-v2
    accTitle: What one agent does with the person's memory
    [*] --> Learns: learning is on where it works
    [*] --> Reads: learning is off there
    Learns --> Reads: the person switches it off
    Reads --> Learns: the person switches it on
    Learns --> Learns: a temporary thread, that run has no memory
```

## The calls

| Procedure | Route | What |
|---|---|---|
| `getMyLearning` | `GET /api/me/learning` | `{coding, agents, chats}` |
| `putMyLearning` | `PUT /api/me/learning` | Set all three. It counts from the next message |

Both are for the person: an API key gets 403.

## The switches

| Switch | Starts | The agent |
|---|---|---|
| `coding` | on | The registry tags it `coding` |
| `agents` | on | A cloud agent that a person made |
| `chats` | off | Any other, an agent of the deployment's own list included |

The first row that fits wins. Switching one off deletes nothing: the agent still recalls what it learned. To delete, use [the lessons calls](lessons.md).

## The claim

The assertion of [`identity/v1`](../person-v1/assertion.md) has the member `memory`:

| `memory` | The run | When |
|---|---|---|
| `write` | Recalls and records | The switch is on |
| `read` | Recalls, and adds nothing | The switch is off, or cannot be read |
| `none` | Has no memory | The thread is temporary, an event of a repository started it, or somebody other than its owner wrote in it |

- A helper session is judged by the thread it came from, too.
- A message of a [project](../shared-projects-v1/memory.md) has no such member: its `project` claim says it.
- An agent must say `memory: true` under `identity/v1` in its card. Any other gets no claim, because it would refuse one it does not know. **Do not turn memory on in an agent that does not say it**: a temporary chat could teach it.
- The orchestrator cannot check that an agent obeys. Use this with agents the deployment trusts.
