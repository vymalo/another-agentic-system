# Projects (v1): The fields of a project: The home

Part 10 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

## The home

A project's home is fixed, as a thread's is ([ADR 0076](../../architecture/09-architecture-decisions.md), decision 6): a
deployment (`cloud`) or one application (`local`). The home's store holds the record, and nothing else writes it. **Another device may hold a copy to
read, never to write.** Moving a project between homes is not offered: the cloud copy of a local project is a new project (step 2 of the recipe).

[Diagram: a local project on a computer that is offline.]

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the home
  [*] --> OnHome: the application holds the project
  OnHome --> Copy: another client of the same person reads it
  Copy --> Copy: its computer is offline: the last copy, read only
  Copy --> OnHome: the computer is back
```

**A local project with its computer offline shows the last copy, read only** (the owner's, row 18): a client keeps what it last read, says it is a
copy and **offers no write**. The server of a deployment never answers a write for a project whose `home` is `local`.

## What a chat is run with

[Vectors: `resolution.json`](../examples/projects/resolution.json)

Next: [part 11](the-fields-of-a-project-11.md).
