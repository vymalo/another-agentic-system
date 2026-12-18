# AG-UI binding: The agent's checks artifact (13 of 14)

[All parts](../the-agent-s-checks-artifact.md)

- **A client that joins** (a connect stream with a cursor inside an open run) gets, after the invocation's
  `SUBAGENT_STARTED`, a `SUBAGENT_STARTED` for every open step subagent, parents first, so what follows closes only things
  it knows. Step subagents that were suspended are not in the preamble.

- **Nesting stays whole**: a subagent never ends while one that runs in it is open, and nothing is open when a run ends
  (the property tests check it over random logs, including suspension and resume).

- **Attribution.** `metadata["vymalo.actor"]` on a step's frames is the actor that reported it: the agent, or, for a step
  the orchestrator reports itself (a relayed tool call, an agent it asked), the actor it names.

- **Untrusted text.** `label` and `detail` come from an agent. The core cuts them (200 and 1000 characters) and drops
  control characters; a client draws them as text.
