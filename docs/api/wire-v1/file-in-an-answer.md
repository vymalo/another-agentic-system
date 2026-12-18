# Wire: a file in an answer

Part of [the wire (v1)](../wire-v1.md). Nothing here is built yet ([ADR 0130](../../architecture/09-architecture-decisions.md)).

An agent hands over a file. The orchestrator stores it by its hash and sends its key in the thread's events. A first-party client asks for a presigned URL only when it wants the bytes.

![A file in an answer goes by key, and the client asks for a presigned URL](file-in-an-answer-seq-1.svg)

[The life of a file key](file-key-lifecycle.md).
