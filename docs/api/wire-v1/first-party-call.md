# Wire: a first-party call

Part of [the wire (v1)](../wire-v1.md). Nothing here is built yet ([ADR 0130](../../architecture/09-architecture-decisions.md)).

An application calls a procedure on the compact signed wire. A trusted edge verifies it, or the orchestrator verifies it in process when no edge stands in front.

```mermaid
sequenceDiagram
  accTitle: A first-party call through the edge to the orchestrator, with its refusals
  participant A as First-party app
  participant E as Edge
  participant O as Orchestrator
  A->>E: POST /rpc/procedure.runAgent, compact signed wire, Accept cbor-seq
  E->>E: check the route's limit, verify each chunk as it arrives
  E-->>A: 401 unsigned or unknown key, 413 over the limit
  E->>O: the verified CBOR and the edge's stamp
  O->>O: decode once into the value the handler reads
  O-->>A: 415 compact_required (JSON on a first-party credential, phase 7)
  O-->>A: 200, a CBOR sequence of frames
```

[Its lifecycle](first-party-lifecycle.md).
