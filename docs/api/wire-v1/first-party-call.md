# Wire: a first-party call

Part of [the wire (v1)](../wire-v1.md). Nothing here is built yet ([ADR 0130](../../architecture/09-architecture-decisions.md)).

An application calls a procedure on the compact signed wire. A trusted edge verifies it, or the orchestrator verifies it in process when no edge stands in front.

![A first-party call through the edge to the orchestrator, with its refusals](first-party-call-seq-1.svg)

[Its lifecycle](first-party-lifecycle.md).
