---
sidebarTitle: "Wire: standard and compact"
---

# The wire (v1): standard for every client, compact for first-party clients

- **Status:** 🚧 planned · design accepted 2026-12-07 ([ADR 0130](../architecture/09-architecture-decisions.md)). The
  "Today" columns describe the code at `5207166d`. Everything under "Target" is a plan; nothing of it is built.
- **Builds on:** ADR 0102 (CBOR beside JSON), ADR 0118 (the CBOR sequence beside SSE) and ADR 0121 (body limits).
  It also builds on ADR 0125 (the chat API as procedures), ADR 0126 (the signed wire to agents) and ADR 0128 (parts).
- **For agents:** the inventory with file and line, the counts, the phases and the guardrails are on
  [the agents' page](../../.agents/docs/api/wire-v1.md).
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

The processes, the limits for large bodies and the protocol constraints are in
[part 2](wire-v1/2-processes-and-limits.md).

## Purpose

Every endpoint of this system serves two kinds of client.

- A **third-party client** speaks the standard protocol of the endpoint: A2A JSON-RPC or HTTP+JSON, MCP over
  Streamable HTTP, JSON, SSE, or the endpoint's OpenAPI document. Nothing on this page changes what it sends or reads.
- A **first-party client** is a client built by the same project as the server. That covers the web, the desktop and
  mobile applications, the orchestrator, the adam agents and the platform's services and command line. It uses the
  compact signed wire for its requests and CBOR for the answers it reads. **It never sends a JSON request body.**

The two kinds reach the same handlers. The format is a layer in front of them, never a second implementation.

## Words

| Word | Meaning |
|---|---|
| **compact signed wire** | The request media type `application/vnd.another.cose+cbor-seq; v=1`. A body of 4 KiB or less is one `COSE_Sign1` message. A larger body is a stream: a signed head, then signed and chained chunks. The codec is the public `adam-cose-stream` crate. |
| **inner type** | The media type of the body inside the signature. It is always a CBOR type: `application/cbor`, or CrateStack's `application/vnd.cratestack.compact+cbor`. |
| **plain CBOR** | `application/cbor` or CrateStack's compact CBOR, sent without a signature. A first-party client that holds no signing key sends this. |
| **answer form** | An answer in `application/vnd.another.cose+cbor-seq; v=1` whose item 0 is unsigned and names the inner type, followed by the answer's own items. |
| **standards-bound endpoint** | An endpoint whose shape a standard fixes for every client: probes, metrics, discovery documents, OAuth and OpenID Connect, third-party webhooks, and the raw bytes of a file. |
| **file key** | The name of a stored file: `threads/<thread>/<sha256>` for an artifact, `file-<thread>-<sha256>` for a person's file. It is never a URL. |

## The rules

1. **Two forms on every endpoint that takes a body.** A server MUST accept the standard form and the compact signed
   wire, unless the endpoint is standards-bound. Plain CBOR is accepted wherever the compact signed wire is.
2. **No JSON from a first-party client.** A first-party client MUST NOT send a JSON request body. It MUST send the
   compact signed wire when it holds a signing key: a device key, or a workload leaf. It sends plain CBOR otherwise.
   A request without a body carries its credential and, from a holder of a key, `Request-Signature`.
3. **The inner type is CBOR.** A CrateStack procedure reads CrateStack's CBOR, with compact keys. A standard body
   travels as the same data model in CBOR, with its text keys. A byte string replaces base64 where JSON carries bytes.
4. **`Accept` chooses the answer**, never the request's media type. A first-party client asks for CBOR, a CBOR
   sequence, or the answer form. A third-party client gets JSON or SSE, as today.
5. **A refusal follows `Accept` too.** A first-party client gets the problem's members as CBOR, or the error item of
   a stream. A third-party client keeps `application/problem+json`. This amends ADR 0102, decision 6, for
   first-party clients only.
6. **A file in an answer is a key.** A first-party client gets the file key, its media type, its size and its hash.
   It asks for a presigned URL when it wants the bytes. A third-party client keeps the download route.
7. **Files go in through object storage.** A first-party client uploads a large file with a presigned `PUT` and sends
   its key. The compact signed wire can carry bytes inline up to each route's limit.
8. **Discovery stays standard.** The agent card, the agent registry, the API catalogue and the key sets are JSON for
   every client. They take no request body.
9. **Enforcement comes last, and only for first-party credentials.** Once every first-party client is compact, a
   server MAY refuse a JSON body sent with a first-party credential: `415 compact_required`. It MUST NOT refuse a
   third-party client for sending JSON.

## The orchestrator's endpoints

One row is one route pattern, or one group of procedures. "Standard" is what a third-party client sends and reads.

| Endpoint | Today | Standard, kept | Target for first-party clients |
|---|---|---|---|
| `POST /rpc/procedure.<name>` (48 procedures) | JSON, CBOR and compact keys in; the same out; streams as a CBOR sequence | JSON in, JSON out; a stream as SSE with JSON items, which CrateStack 0.23.1 serves for subscriptions only (a gap to close) | the compact signed wire in, verified by a trusted edge or in process; CBOR, CBOR sequence or the answer form out |
| `POST /public/rpc/procedure.<name>` (4 procedures) | the same, no sign-in | JSON | plain CBOR in, since a reader with no account holds no key; CBOR out |
| `GET /api/threads/{threadId}/artifacts/{sha256}` and the two shared forms | the bytes, or a redirect to a presigned URL | the bytes or the redirect | the key arrives in the event; a new procedure answers a presigned URL |
| `POST /api/threads/{threadId}/attachments`, `POST` and `DELETE /api/files/{threadId}`, `GET` and `DELETE /api/files/{threadId}/{sha256}` | raw bytes in, JSON out | raw bytes in, JSON out | a presigned `PUT` for the bytes, then the key in a procedure; answers in CBOR |
| `GET /api/threads/{threadId}/export` | a JSON or Markdown file | the file | the file: a document a person saves is content, not a wire format |
| Thread tools, on the agents' listener | MCP JSON-RPC in JSON, with a detached `Request-Signature` | MCP over Streamable HTTP, for an agent that is not ours | MCP over the compact signed wire, inner type CBOR, signed by the agent's leaf |
| The credential broker's four routes, on its internal listener | JSON in and out | none: only first-party callers | plain CBOR or the compact signed wire in; CBOR out |
| `POST /webhooks/ci`, `POST /webhooks/github` | JSON, signed by HMAC | the provider's format | standards-bound: unchanged |
| `/mcp`, for third-party MCP clients | MCP over Streamable HTTP | the same | standards-bound: unchanged |
| OAuth callback, client metadata, `/.well-known/api-catalog`, `/healthz`, `/readyz`, `/metrics` | standard | the same | standards-bound: unchanged |

## What the orchestrator sends

| Call | Today | Target |
|---|---|---|
| An agent of ours, `wire: compact` | the compact signed wire, inner CrateStack CBOR; a file part is refused | the same, and parts travel too: references as data parts, small files as byte strings |
| An agent of ours, `wire: a2a` (the chart's `coder`, `chat` and `browser` today) | A2A JSON-RPC and SSE, with a bearer | moved to `wire: compact` once the agent's image serves the signed binding and parts |
| An agent that is not ours, `wire: a2a` | A2A JSON-RPC and SSE | unchanged: the standard is what it speaks |
| A utility model call (titles, descriptions) | the compact signed wire around a JSON Responses body; a JSON answer | inner type CBOR, and `Accept` asks for CBOR, once the model endpoint takes it |
| The Platform API, from the provisioner | a JSON body, a JSON answer | the compact signed wire with the orchestrator's leaf; `Accept: application/cbor` |
| The credential broker, from the run client | a JSON body | plain CBOR or the compact signed wire |
| Agent cards, the agent registry, key sets, OpenID Connect | JSON discovery documents | unchanged: standards-bound |
| A person's MCP servers, OpenBao, object storage, the dac-plane provider | each one's own protocol | unchanged: third-party |

## The web and the desktop application

The web sends every procedure call as JSON today and reads streams as CBOR. The target has two steps.

1. **Plain CBOR now.** The web encodes every call with the CBOR codec it already uses to read streams. It asks for
   CBOR answers. The DPoP proof is unchanged: a proof covers the method and the URL, never the body.
2. **The compact signed wire later.** Once the web holds a device key in the browser, it signs its calls like the
   other applications. The desktop application runs the web's build, so it follows the same two steps.

## Phases

Each phase is one pull request in each repository it touches. The order and the guardrail of each are on
[the agents' page](../../.agents/docs/api/wire-v1.md#phases).

| Phase | What changes |
|---|---|
| 0 | This design, in this repository and in adam-rs and the platform. No code. |
| 1 | The guardrails: a list of today's JSON paths that may only shrink, and a test that records each first-party request. |
| 2 | Parts on the compact wire, then the chart's own agents move to `wire: compact`. |
| 3 | The thread tools over the compact signed wire. |
| 4 | The web sends plain CBOR and reads CBOR answers. |
| 5 | The broker, the provisioner and the utility model calls leave JSON. |
| 6 | Refusals follow `Accept`, file keys and presigned URLs for first-party clients, and an in-process verifier for `/rpc`. |
| 7 | Enforcement for first-party credentials, once the list of JSON paths is empty. |
