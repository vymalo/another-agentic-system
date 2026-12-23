# kagent

Back to [Agent hosts](agent-hosts.md).

Two paths, both A2A 1.0:

- kagent 0.10: `/api/a2a/{namespace}/{name}`, when the client sends `A2A-Version: 1.0`. An agent is a plain Deployment.
- kagent 1.x: `/agents/{namespace}/{name}` (alpha, on Agent Substrate).

The scenario is [`cargo xtask dev e2e kagent`](../../../dev/README.md) (`KAGENT_VERSION=0.10` or `1.x`, written 2026-10-07 against `v0.10.3` and `v1.0.0-alpha8`, **not yet run**).

It is plain A2A with no extension of ours, so:

- no steps, streamed text, UI surfaces, release channels or thread tools;
- kagent's default authentication reads no credential;
- a paused task reaches the person as its question only (kagent's HITL extension is not activated).

**A first message names no contextId** (ADR 0055). kagent assigns it and refuses one it did not assign (from its source). So the thread's binding adopts the one it answers with and sends every later message in it.
