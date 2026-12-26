---
sidebarTitle: "Shared projects (v1)"
---

# Shared projects (v1)

- **Status:** in work ([ADR 0139](../architecture/09-architecture-decisions.md)). Built: projects, people, invitations, the pledge, the hand-over, the chats, agents and teams, the line and the usage, which needs [`projects.gateway`](config/people/projects.md). Not built: copying a chat in, whose procedure answers 404 `projects_off` everywhere.
- **Off** without the configuration's [`projects`](config/people/projects.md) section: every procedure answers 404 `projects_off`. Leave it off until the model gateway counts a run for the owner.
- **Schema:** [`chat/projects.cstack`](../../orchestrator/schema/chat/projects.cstack). **Examples:** [one call of each procedure](examples/shared-projects/calls.json), which the tests read.
- **Beside it:** [Projects (v1)](projects-v1.md) proposes repositories and instructions for a project. Nothing of it is built, and its members and routes are replaced by this page.

A project is a set of chats, agents, teams, documents and a memory that several people use. A person who is not in it gets 404 `project_not_found`, administrators included.

```mermaid
sequenceDiagram
    accTitle: A message finds its chat
    participant P as Person's app
    participant L as Their line
    participant O as Orchestrator
    P->>L: runAgent on the line: what they need
    L->>O: the chats this person can read, at most 20
    L-->>P: vymalo.project-proposal: words and places
    P->>P: the person picks a place, the device signs the words for it
    P->>O: createProjectThread, for a new chat only
    P->>O: runAgent on that chat
    alt still in the project
        O-->>P: the answer, for every reader of the chat
    else removed meanwhile
        O-->>P: 404 project_not_found, nothing is kept
    end
    P->>O: closeProjectProposal(sentTo)
```

```mermaid
stateDiagram-v2
    accTitle: A message to a shared chat
    [*] --> proposed: the line suggests a place
    proposed --> closed: the person sends nothing
    proposed --> running: sent
    proposed --> waiting: sent while a run is on
    proposed --> paused: sent while the project is paused
    waiting --> running: its turn
    paused --> running: the pause ends within 24 hours
    paused --> expired: the signature is over 24 hours old
    expired --> running: its writer sends it again
    running --> [*]
    closed --> [*]
```

- [People and invitations](shared-projects-v1/people.md)
- [Chats](shared-projects-v1/chats.md)
- [The line, and what it may suggest](shared-projects-v1/line.md)
- [The owner's pledge](shared-projects-v1/pledge.md)
- [The memory](shared-projects-v1/memory.md)
- [For a service that serves a project](shared-projects-v1/services.md)
- [Refusals](shared-projects-v1/refusals.md)
