# Ports and artifacts

The terms of the boundaries. Back to [Concepts](../concepts.md).

## Port and adapter

A *port* is a Rust trait at a boundary, such as the store or the agent client. An *adapter* is the code behind one side of it, in a crate of its own. A binary only wires the chosen ones together.

::: in-depth Swapping one
Implementations are chosen at build time, not loaded as plugins, and each port ships a conformance testkit (ADR 0009). An inbound protocol surface is an adapter too: the core never sees the protocol. [Orchestrator](../orchestrator.md)
:::

## Platform registry

The list of agents a platform provisions. The orchestrator reads it live, beside the deployment's agents file, when a registry URL is set. If it cannot be read, none of its agents is listed.

::: in-depth In the code, and what is proven
The port is `AgentRegistry`; the platform's reader is the crate `orch-registry-platform`. The dev stack uses a mock registry; a run against a real platform is *unverified*. [Who may use a platform agent](../api/config/roles-and-permissions/roles-and-permissions-15.md#who-may-use-a-platform-agent), ADR 0022, ADR 0045
:::

## Artifact

A result an agent hands over, apart from its replies, recorded as an `artifact` event. The bytes of a kept file are in the artifact store under their content hash; the log holds the reference. The store is a port with a directory and an S3 implementation (ADR 0032). For code the result is in git (ADR 0003).
