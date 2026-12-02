---
sidebarTitle: "0118 · A CBOR sequence beside SSE"
---

# ADR 0118 — The AG-UI routes answer a CBOR sequence beside SSE

- **Status:** accepted (2026-12-02) by the owner, who allowed additive changes to the orchestrator for this: *"External clients will use what ever protocol they like, like JSON. Here, we deal only with performance stuffs."* and *"Requests only has Compact COSE stream, answers also has compact stream, but Compact CBOR stream"*. Amends [ADR 0102](0102-cbor-is-a-second-media-type-of-the-same-bodies.md) decision 7 (SSE stays JSON) for the AG-UI routes only.

## Context

An application client of ours (a phone or desktop app) reads the AG-UI stream through the edge. SSE writes every event as JSON text with a `data:` prefix. On a phone the text costs parse time and bytes, and the client already holds a CBOR reader. The platform's other compact answer is the model gateway's `application/cbor-seq`. It sets the pattern. Each item is an array whose first member is the kind. Lengths are definite. A keep-alive item exists. A reader skips a kind it does not know. External clients keep JSON and SSE. Nothing is removed.

## Decision

1. **Negotiated by `Accept`.** A client that sends `Accept: application/cbor-seq` and ranks it above `text/event-stream` gets the compact stream. A tie, `*/*`, `text/*` and no header give SSE, so no client that works today changes. An `Accept` that names neither stays 406. Every route that streams AG-UI events takes it: `POST /agui/agents/{agentId}`, the three connect routes. The history route is a JSON page and is not affected.
2. **The items** (layout `agui/1`, response header `Another-Stream: agui/1`, `Content-Type: application/cbor-seq` with no parameter, [RFC 8742](https://www.rfc-editor.org/rfc/rfc8742.html)):

   | Item | Shape | SSE equivalent |
   |---|---|---|
   | frame | `[1, id, event]` | `data:` (the event as a map, the same value as the JSON) and `id:`; `id` is the log `seq` on a resume point, else `null` |
   | head | `[2, seq]` | the `id:` with no `data:` that says where the log ends |
   | keep-alive | `[6]` | the `: keepalive` comment, after the same silence (15 s by default) |

   Definite lengths only. A reader skips an array whose kind it does not know, and an event whose `type` it does not know.
3. **Resume does not change.** The client sends the last `id` it saw as `Last-Event-ID`. Any replica replays from there. The lifetime (60 s by default) and `?mode=run` work as before. The ids are the same numbers in both formats, so a client may switch formats between reconnects.
4. **One stream, two writers.** The surface builds one stream of frames and heads, and the format only decides how an item is written. The projection, the overlay of live text, the stream budget and the permits do not know the format.
5. **Where the code lives.** `orch_agui_proto::compact` (feature `compact`, off by default) holds the encoder and the incremental decoder. A client of the types can read the stream without the server. The code follows the RFC and this ADR and shares nothing with another repository.
6. **The resource API's negotiation lets it through.** `cbor::negotiate` (ADR 0102) treats `application/cbor-seq` like `text/event-stream`: the route decides, and a non-streaming route answers JSON as it does for the SSE header.
7. **Goldens.** `docs/api/examples/agui-cbor/<name>.agui.cbor-seq` is each JSON golden of `docs/api/examples/agui/` encoded by the test `orch-agui-proto/tests/compact.rs`. The test fails when one is stale, and `UPDATE_CBOR_GOLDENS=1` rewrites them. No file is written by hand.

## Consequences

- Both formats are served and tested; SSE remains the default and the contract of `docs/api/chat-api.yaml` lists the new media type beside it (`AgUiCompactItem`).
- A response now varies by `Accept`: both formats send `Vary: Accept`.
- A client that wants the smaller stream pays one decoder; the saving on the goldens is in `tests/compact.rs` (`the_compact_stream_is_smaller_than_the_sse_one`).

## Confirmation

Three test files hold it:

- `orchestrator/crates/agui-proto/tests/compact.rs`: every golden, whole, a byte at a time and in odd pieces, and the committed variants.
- `orchestrator/crates/surface-agui/tests/compact.rs`: run, connect, resume, keep-alive and the `Accept` rules over HTTP.
- `orchestrator/crates/surface-agui/tests/contract.rs`: `the_compact_stream_is_what_the_contract_says`.
