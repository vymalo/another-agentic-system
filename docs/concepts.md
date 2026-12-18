# Concepts

The words this documentation uses, one line each. Open a part for the detail.
[Architecture](architecture.md) has the components; [Orchestrator](orchestrator.md) says how it works.

## Work

[Work](concepts/work.md):

- **Thread**: one conversation, with an owner, a state and an event log.
- **Job**: the work a message starts on a thread with no open job.
- **Run**: one AG-UI stretch of a thread, from `RUN_STARTED` to its end ([detail](concepts/run.md)).
- **Task**: A2A's unit of work, held by the agent.
- **Event log**: the append-only record that is the chat.

## Agents

[Agents](concepts/agents.md):

- **Agent**, **agent card**, **folder agent**, **remote agent**.
- **A2A extension**: an optional addition an agent lists on its card.

## Ports

[Ports and artifacts](concepts/ports.md):

- **Port** and **adapter**: a trait at a boundary, and the code behind it.
- **Platform registry**: a platform's live list of agents.
- **Artifact**: a result an agent hands over.

## Plumbing

[Plumbing](concepts/plumbing.md):

- **Dispatcher**, **outbox**, **inbox**: how commands go out and reports come in.
- **Control plane** and **worker**: the two process roles.
- A [figure](concepts/plumbing.md#how-the-terms-relate) shows how they relate.
