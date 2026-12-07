---
sidebarTitle: "Wire: processes and limits"
---

# The wire (v1), part 2: processes, large bodies and protocol constraints

Part 1 is [the wire (v1)](../wire-v1.md): the rules and the endpoints. This part holds the two processes, the rules
for large bodies and what the A2A and MCP specifications allow. Nothing here is built yet
([ADR 0130](../../architecture/09-architecture-decisions.md)).

## A first-party call

An application calls a procedure on the compact signed wire. A trusted edge verifies it, or the orchestrator verifies
it in process when no edge stands in front.

```mermaid
sequenceDiagram
  accTitle: A first-party call through the edge to the orchestrator, with its refusals
  participant A as First-party app
  participant E as Edge
  participant O as Orchestrator
  A->>E: POST /rpc/procedure.runAgent, compact signed wire, inner compact CBOR, Accept cbor-seq
  E->>E: check the route's limit, then verify each chunk as it arrives
  E-->>A: 401 unsigned or unknown key, 413 over the limit
  E->>O: the verified CBOR and the edge's stamp
  O->>O: decode once into the value the handler reads
  O-->>A: 415 compact_required, a JSON body on a first-party credential (phase 7)
  O-->>A: 200, a CBOR sequence of frames
```

```mermaid
stateDiagram-v2
  accTitle: The lifecycle of a first-party request, from received to answered or refused
  [*] --> Received
  Received --> Verifying: compact signed wire
  Received --> Decoding: plain CBOR, or JSON from a third party
  Verifying --> Refused401: bad signature, unknown key, replay
  Verifying --> Refused413: over the route's limit
  Verifying --> Busy503: the replica's body budget is full
  Verifying --> Decoding: every chunk verified
  Decoding --> Refused400: malformed CBOR, too deep, trailing item
  Decoding --> Refused415: JSON on a first-party credential, from phase 7
  Decoding --> Handled
  Handled --> Answered: CBOR, a CBOR sequence or the answer form, as Accept asks
  Refused401 --> [*]
  Refused413 --> [*]
  Busy503 --> [*]
  Refused400 --> [*]
  Refused415 --> [*]
  Answered --> [*]
```

## A file in an answer

An agent hands over a file. The orchestrator stores it by its hash and sends its key in the thread's events. A
first-party client asks for a presigned URL only when it wants the bytes.

```mermaid
sequenceDiagram
  accTitle: A file in an answer goes by key, and the client asks for a presigned URL
  participant G as Agent
  participant O as Orchestrator
  participant S as Object store
  participant A as First-party app
  G->>O: a file part, or an uploads/v1 reference
  O->>S: PUT threads/<thread>/<sha256>
  O-->>A: an event with the key, the media type, the size and the hash
  A->>O: a procedure that asks for a presigned URL of the key
  O-->>A: 404, the key is not the caller's thread
  O-->>A: the download route, when the store cannot presign
  O-->>A: url and expiresAt, a short presigned GET
  A->>S: GET the presigned URL
```

```mermaid
stateDiagram-v2
  accTitle: The lifecycle of a file key, from stored to fetched or expired
  [*] --> Stored
  Stored --> KeySent: the event carries the key
  KeySent --> UrlAsked: the client wants the bytes
  UrlAsked --> NotFound: not the caller's thread
  UrlAsked --> Downloaded: the store cannot presign, the route streams the bytes
  UrlAsked --> UrlIssued: presigned GET
  UrlIssued --> Fetched: GET before the expiry
  UrlIssued --> Expired: the expiry passed, ask again
  Expired --> UrlAsked
  NotFound --> [*]
  Downloaded --> [*]
  Fetched --> [*]
```

## Large bodies

The compact signed wire can carry up to 64 MiB. Each route keeps its own lower limit, and large files go through
object storage.

| Rule | Value |
|---|---|
| The ceiling of the compact signed wire | 64 MiB, the edge's largest signed stream |
| A procedure of the resource API | 1 MiB, unchanged (ADR 0121) |
| `runAgent` | 8 MiB, unchanged (ADR 0121) |
| A person's file through the API | `artifacts.maxFileBytes`, 10 MiB by default, unchanged |
| The agents' listener | 1 MiB, unchanged |
| A chunk of a signed stream | at most 1 MiB; a verifier holds one chunk at a time |
| A file over a route's limit | a presigned `PUT` to object storage, then its key |

1. **Refuse before reading.** A declared length over the route's limit is `413` before a byte is read. A stream with no
   declared total is counted, and the chunk that passes the limit is `413`.
2. **Verify as the bytes arrive.** Each chunk is verified before it is handed on. A server never holds a whole
   unverified body.
3. **Encode as the bytes leave.** A first-party client signs chunk by chunk from its source. Today's encoder takes the
   whole body in memory, so the codec needs a streaming encoder before any body grows past a few MiB.
4. **Backpressure.** The server reads a body only as fast as the handler takes it. A replica holds a byte budget, a
   `tokio::sync::Semaphore` of KiB permits. When the budget is spent the answer is `503 body_budget_busy` with
   `Retry-After`. A body that stops arriving is `408`.
5. **Answers stream.** A CBOR sequence is written item by item. A keep-alive item goes out after the same silence as
   today, 15 s.

## What the protocols allow

### A2A

*Verified 2026-12-07*, in the A2A specification at release 1.0.0 (`docs/specification.md` of `a2aproject/A2A`, commit
`33e0c1a`).

| Section | What it says | What this design does |
|---|---|---|
| 12, 12.1 | An implementer MAY create a custom protocol binding. It MUST implement all core operations, keep the data model and its semantics, and document the binding. | The compact signed wire is a custom binding of A2A, not an extension. It carries every operation of `a2a.cstack`. |
| 12.2 | A binding MUST say how it encodes binary data. | A part's bytes are a CBOR byte string, never base64. |
| 5.8, 12.7 | A custom binding SHOULD be named by a URI in `supportedInterfaces[].protocolBinding`. A breaking change takes a new URI. | The card names it by a URI, in place of today's `COMPACT-COSE`, and reads the old name for one release. |
| 12.3 | A binding MUST say how service parameters travel. | The extensions a call activates are the input's `extensions` member, as today. |
| 9, 11 | JSON-RPC uses `application/json`; HTTP+JSON SHOULD use `application/a2a+json`. | Both stay as they are for third-party clients. |
| 4.6 | An extension adds data at the message and artifact extension points. Its URI holds a version, and a breaking change takes a new URI. | Every extension rides inside the binding unchanged. No extension changes the wire. |

### MCP

*Verified 2026-12-07*, in the MCP specification of 2026-07-28
(`docs/specification/2026-07-28/basic/transports/index.mdx` of `modelcontextprotocol/modelcontextprotocol`, commit
`1df64b2`).

| What it says | What this design does |
|---|---|
| JSON-RPC messages MUST be UTF-8 encoded. | The `/mcp` surface and every third-party MCP server keep UTF-8 JSON over Streamable HTTP. |
| A custom transport MAY be built. It MUST keep the JSON-RPC message format, the message patterns and the per-request metadata model. | The thread tools get a custom transport: each message is signed on the compact signed wire. |
| Streamable HTTP posts `application/json` and accepts `application/json` and `text/event-stream`. | Unchanged for third-party clients. |
| An extension is announced in the `extensions` map of the capabilities, under a vendor prefix. | No extension is needed: the transport is chosen by configuration, as `wire` is for agents. |

The thread tools' inner type is CBOR, the same JSON-RPC members in CBOR. That departs from the UTF-8 rule. It is allowed
only when both ends are first-party. The alternative, UTF-8 JSON inside the signature, keeps the letter of MCP and puts
JSON bytes in a first-party request. The owner decides between the two before phase 3.

### CrateStack

*Verified 2026-12-07* in the source of `cratestack-axum` 0.23.1: a `@stream` procedure answers a CBOR sequence only,
and SSE is served for model subscriptions only. A third-party client of `runAgent` therefore has no SSE today. The
target adds SSE with JSON items on `Accept: text/event-stream`.
