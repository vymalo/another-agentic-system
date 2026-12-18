# Agents

The terms of who does the work. Back to [Concepts](../concepts.md).

## Agent

Something the orchestrator hands work to. It is a remote agent, reached by an A2A agent-card URL, or one hosted in-process behind the off-by-default feature `agent-local` (ADR 0015). The orchestrator has no code path of its own for any one agent.

### Agent card

The A2A document in which an agent describes itself, its extensions among other things. The orchestrator reads it live, from the URL it knows the agent by (ADR 0007, ADR 0008).

### Folder agent

An adam agent that is only a directory (instructions and what goes with them), served by `adam-agent` with no build of its own. The orchestrator sees an ordinary A2A agent (ADR 0014).

### Remote agent

An agent reached over A2A, wherever it runs. A folder agent served this way is a remote agent too.

## A2A extension

An optional addition to A2A, named by a URI, that an agent lists on its card. An agent that lists none is a plain A2A agent and still works.

::: in-depth How an extension behaves
It is read live, fails closed and can be removed without breaking plain A2A. [A2A extensions](../api/extensions.md) says which are built. ADR 0008
:::
