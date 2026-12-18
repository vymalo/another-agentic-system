# Wire: a file in an answer

Part of [the wire (v1)](../wire-v1.md). Nothing here is built yet ([ADR 0130](../../architecture/09-architecture-decisions.md)).

An agent hands over a file. The orchestrator stores it by its hash and sends its key in the thread's events. A first-party client asks for a presigned URL only when it wants the bytes.

```mermaid
sequenceDiagram
  accTitle: A file in an answer goes by key, and the client asks for a presigned URL
  participant G as Agent
  participant O as Orchestrator
  participant S as Object store
  participant A as First-party app
  G->>O: a file part, or an uploads/v1 reference
  O->>S: PUT threads/<thread>/<sha256>
  O-->>A: an event with the key, media type, size and hash
  A->>O: a procedure that asks for a presigned URL of the key
  O-->>A: 404, the key is not the caller's thread
  O-->>A: the download route, when the store cannot presign
  O-->>A: url and expiresAt, a short presigned GET
  A->>S: GET the presigned URL
```

[The life of a file key](file-key-lifecycle.md).
