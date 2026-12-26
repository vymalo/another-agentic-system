# Memory: what agents learned

Part of [A person's memory (v1)](../memory-v1.md). An agent with a memory of its own keeps lessons: what goes wrong, and what to do about it. The orchestrator keeps none. It asks the agents, and gives the person one list to read and delete from.

**Status:** built, off unless the deployment writes the `memory` section. Without it each call answers 404 `memory_disabled`.

```mermaid
sequenceDiagram
    accTitle: Reading and deleting lessons
    participant P as Person
    participant O as Orchestrator
    participant A as Each agent
    P->>O: listMyLessons for a place
    O->>O: may this person see the place?
    alt a project they are not in, or an agent they may not use
        O-->>P: 404
    else
        O->>A: read the live card
        alt the card offers memory/v1 and identity/v1
            O->>A: list, signed as the person
            alt it answers in 15 seconds
                A-->>O: its lessons, page by page
            else
                A--xO: no answer
                O->>O: name the agent in unanswered
            end
        else
            O->>O: the agent has no lessons to list
        end
        O->>O: join them by id, turn contexts into threads
        O-->>P: one page
    end
    P->>O: forgetMyLesson
    O->>A: forget, signed as the person
    alt the agent says it is not theirs to delete
        A-->>O: unsupported operation
        O-->>P: 403
    else
        A-->>O: whether it had it
        O-->>P: forgotten, unanswered, complete
    end
```

```mermaid
stateDiagram-v2
    accTitle: A lesson, as the person sees it
    [*] --> Local: one agent learned it
    Local --> Shared: it held up and was reviewed
    Local --> Gone: forgotten
    Shared --> Gone: forgotten by someone who may
    Shared --> Shared: a member of the project asks, 403
    Local --> Partly: one agent did not answer
    Shared --> Partly: one agent did not answer
    Partly --> Gone: the same call again
    Gone --> [*]
```

## The calls

| Procedure | Route | What |
|---|---|---|
| `listMyLessonPlaces` | `GET /api/me/lesson-places` | The places, with how many lessons each holds. |
| `listMyLessons` | `GET /api/me/lessons?place=&placeId=&search=&cursor=&limit=` | The lessons of one place, the last changed first. |
| `forgetMyLesson` | `DELETE /api/me/lessons/{lessonId}?place=&placeId=` | Delete one, with its evidence. Idempotent. |
| `forgetMyLessons` | `DELETE /api/me/lessons?place=&placeId=` | Delete all of the place that the person may delete. |

All four are for the person: an API key gets 403.

## The places

| `place` | `placeId` | What it holds | Which agents are asked |
|---|---|---|---|
| `person` | none | What all agents of the person share. | Those the person may use. |
| `agent` | the agent's id | What that agent learned with the person. | That one. |
| `project` | the project's id | What agents learned in the project. | Every agent of the registry: one that left the project keeps what it learned there. |

An agent's own place needs the agent's name for itself, `params.agent` under `memory/v1` in its card. An agent without it has no `agent` place here.

A project's place needs `project: true` under `identity/v1`, as [a project's memory](../shared-projects-v1/memory.md) does.

## What is missing is said

- `unanswered` lists the agents that could not be asked. In a project it lists only those the person may use.
- `complete` is `false` when anything may be missing:
  - an agent that is not named did not answer;
  - a source of agents could not be read;
  - an agent holds more than the 20 pages (about 1,000 lessons) read of each.
- After a deletion with `complete: false`, an agent may still hold the lesson. The same call again is harmless.

## Threads

An agent names the conversation it learned in by its own context. The orchestrator turns that into a thread only when the person may open it. That is a thread of their own, a chat the whole project reads, or their own `only_me` chat. `sources` holds the newest 20 of those. `conversations` counts them all, so a person sees that there are others, not which.

## Limits

| What | Value |
|---|---|
| `limit` | 1 to 100, default 50 |
| `search`, the lesson's id, the agent's cursor | 128 bytes |
| Time for one agent | 15 seconds for the whole call |

A lesson's words are an agent's, and may repeat what somebody else wrote. A client shows them as text. They are in no log line and no error, and no answer is cached.
