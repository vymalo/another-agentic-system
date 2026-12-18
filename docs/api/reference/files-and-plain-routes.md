# Files and plain routes

[Index](../reference.md); [how a call works](how-a-call-works.md).

A file is a procedure too ([ADR 0133](../../architecture/09-architecture-decisions.md)). A file in an answer is a stream of `FileFrame` items: a `head` (type, name, size), then `data` pieces or one `redirect`. A file in a call is the argument `data` of type `Bytes`, sent as CBOR (JSON writes it as an array of integers). Contracts: [`attachments.md`](../attachments.md), [`files.md`](../files.md).

The orchestrator serves no other API. These stay plain HTTP because none is a call: `/healthz`, `/readyz`, `/metrics`, the OAuth callback and client metadata document, `/.well-known/api-catalog`, `/webhooks/*` and `/mcp`.
