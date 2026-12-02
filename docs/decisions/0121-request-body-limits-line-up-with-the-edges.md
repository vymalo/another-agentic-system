---
sidebarTitle: "0121 · Body limits and the edge's"
---

# ADR 0121 — Request body limits line up with the edge's

- **Status:** accepted (2026-12-02) by the owner, who allowed additive changes to the orchestrator for the edge route. It changes no number. It records which numbers hold and why, and pins them with tests.

## Context

Requests to the orchestrator now pass through the edge, which has limits of its own. The edge is not in this repository. Its numbers are *verified 2026-12-02* by reading its source and its configuration schema.

| Limit | Where | Number |
|---|---|---|
| A request signed with `Request-Signature` | the edge, `limits.maxBodyBytes` | 1 MiB. The edge reads the body before it decides, and refuses a larger one with 413 |
| A signed stream | the edge, `limits.maxStreamBytes` | 64 MiB. The body is checked as it arrives |
| Bodies the edge holds in memory at once | the edge | 64 bodies and 64 MiB in all |
| The resource API, in JSON and in CBOR | the orchestrator | 1 MiB |
| The run route, `POST /agui/agents/{agentId}`, in JSON and in CBOR | the orchestrator | 8 MiB |
| Webhooks | the orchestrator | 256 KiB and 5 MiB. They are machine routes and do not pass the edge |
| A file | the orchestrator | a presigned upload, `artifacts.upload.maxBytes`. It does not pass the edge |

The edge's limits are global. A route cannot lower them.

## Decision

1. **No number changes.** The orchestrator never accepts more than the edge lets through a signed stream. Its largest body, 8 MiB, is well under 64 MiB.
2. **The resource API's 1 MiB is the edge's 1 MiB.** A resource request that fits through `Request-Signature` fits the orchestrator, in JSON and in CBOR.
3. **The run route's 8 MiB is above the edge's 1 MiB.** A run between 1 MiB and 8 MiB cannot be signed with `Request-Signature`. It goes as a signed stream, which is what our SDK sends by default. The edge unwraps the stream and the orchestrator reads the data as CBOR or JSON up to 8 MiB.
4. **A stream between 8 MiB and 64 MiB** passes the edge and is refused by the orchestrator with 413 after the upload. The edge cannot say 8 MiB for one route. This stays until the edge has per-route limits. Files that large go as presigned uploads.
5. **How an oversize body is refused differs by encoding, and stays so.** A JSON body over 1 MiB on the resource API is a 400 (the extractor's refusal). A CBOR body over 1 MiB is a 413. The run route answers 413 for both. A client treats both as "too large".
6. **The numbers are pinned.** A change to one of them fails a test first, so it is a decision.

## Consequences

- The SDK sends a run over 1 MiB as a signed stream, never as `Request-Signature`.
- The one gap is decision 4, a wasted upload for a body over 8 MiB. It is a cost, not a hole.

## Confirmation

`orchestrator/crates/surface-agui/tests/body_limits.rs` holds the numbers at their edges.

- The run route reads a JSON body just under 8 MiB. It refuses one just over 8 MiB with 413.
- The resource API refuses a JSON body and a CBOR body over 1 MiB. It reads one just under 1 MiB.
