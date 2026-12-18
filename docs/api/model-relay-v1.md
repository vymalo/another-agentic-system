# A2A extension: model relay (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/model-relay/v1`
- **Status:** 🚧 planned · **accepted (2026-11-26), kept by the owner's decision of that day ("the relay stays for agents that are not adam and do not sign their calls"); nothing is built.** Proposed 2026-10-11, at the owner's request. Acceptance keeps the relay and its scope; every name, status code, default and shape here, and the open questions, are still proposed, for the owner to confirm.
  The proof is not built either: ANR-912's scenario (the real adam with no model key of its own answers through the thread's endpoint; `mock-model`'s journal shows the orchestrator's key, never one from A2A). It uses adam as a stand-in; whether it proves the relay for agents that are not adam is the owner's to re-scope.
  (Where *Used by* below says adam-rs needs a client side, read it with that decision: an adam agent's calls are carried by ADR 0084 and ADR 0101; a note, not his decision.)
  Original status text: The direction is the owner's (the quote below, and the shape he listed: an OpenAI-compatible endpoint per thread, the card
  declares it, the message metadata carries `{url, token, expiresAt, models}`, `POST {url}/v1/chat/completions` and `/v1/models`, the orchestrator forwards with its own key, records usage, enforces a
  budget, lets the person pick the model, passes SSE through, no key in A2A). Every other name, status code and default here is proposed.
- **Decided in:** [ADR 0063](../architecture/09-architecture-decisions.md); the optional-extension pattern is
  [ADR 0008](../architecture/09-architecture-decisions.md), the endpoint and token follow [`thread-tools/v1`](thread-tools-v1.md), the usage record is
  [`usage/v1`](usage-v1.md)'s event ([ADR 0056](../architecture/09-architecture-decisions.md)), the named model endpoints are [ADR 0005](../architecture/09-architecture-decisions.md) and
  [ADR 0035](../architecture/09-architecture-decisions.md).
- **Served by:** the orchestrator (a surface). **Used by:** agents whose card lists the extension (adam-rs needs a client side: a model provider whose base URL and key come from the message).

> **Note, 2026-12-05: the person's pick is built elsewhere.** Two extensions let a person choose the model, or the
> reasoning effort, for a thread or a message: [`model-pick/v1`](model-pick-v1.md) and adam's `reasoning/v1`. The
> orchestrator and the web build both, and adam-rs serves them (*verified 2026-12-05* against the adam-rs revision this
> repository pins, `crates/adam-a2a/src/extensions.rs`). Where this page says the relay "serves the model the person picked", or the
> web shows a model chip because of it, read that as already covered by those extensions. What stays proposed here is the
> relay itself: an endpoint per thread for an agent that does not sign its calls. The relay does not replace the pick.

## Purpose

The owner, 2026-10-11: "We should have more concepts like that [thread-tools/v1] too. E.g for the permission tier, the networking tier or even the raw model and OpenAI compatible server configuration."

An agent needs a model. Today it holds its own endpoint and key, so the orchestrator can neither choose the model for a thread, nor stop a thread that spends too much, nor see the spend of a call the agent
made. With this extension the agent asks the orchestrator for a model: **one OpenAI-compatible endpoint per thread**, opened by a token. The orchestrator forwards the call to the model server it is configured
with, using **its own key**, records the usage, enforces a budget and serves the model the person picked. **No model key ever travels in A2A.**

An agent whose card does not list the extension uses its own model, as today, and the web shows it no model chip.

## Who does what

| Part | Does |
|---|---|
| **Agent** | Lists the extension. When a message activated it: sends its model calls to `{url}/v1/chat/completions` with the token as its API key, takes the model list from `/v1/models`, and does not report those calls again through [`usage/v1`](usage-v1.md). |
| **Orchestrator** | Activates it only when the live card lists it and a relay is configured. Mints the token, serves the two routes, resolves the model, checks the budget, forwards with its own key, passes the stream through, records one `model_usage` per call. Never logs a prompt or an answer. |
| **Model server** | Any OpenAI-compatible endpoint named in the orchestrator's configuration ([`config.md`](config.md), `models.endpoints`). Knows nothing of threads or people. |
| **Web** | Shows a model chip in the composer, only for an agent whose card lists the extension. Sends the person's pick with each message. |

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Orchestrator (adapter), Agent (card lists model-relay/v1), Relay (orchestrator surface), Model server (named endpoint), Event log.
  autonumber
  participant O as Orchestrator (adapter)
  participant A as Agent (card lists model-relay/v1)
  participant R as Relay (orchestrator surface)
  participant U as Model server (named endpoint)
  participant L as Event log

  O->>A: message, A2A-Extensions: model-relay/v1, metadata {url, token, expiresAt, models, model}
  A->>R: POST url/v1/chat/completions, Authorization Bearer token, stream true
  R->>R: verify the token, resolve the model, budget, concurrency, size
  R->>U: POST baseUrl/chat/completions, the orchestrator's key, the upstream model, stream_options.include_usage
  U-->>R: data chunks
  R-->>A: the same chunks, as they arrive
  U-->>R: the last chunk with usage, then DONE
  R->>L: model_usage (the agent, a call id the relay made)
  R-->>A: DONE
  A->>R: GET url/v1/models
  R-->>A: the models the token allows
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  accDescr: A state diagram with 8 states: Refused, Forwarding, Streaming, Answered, UpstreamFailed, Finished, Cancelled, TimedOut.
  [*] --> Refused: bad token 401, Host or Origin 403, unknown model 404, too large 413, budget used 429, too many calls 429
  [*] --> Forwarding: every check passes
  Forwarding --> Streaming: the first upstream byte of a streamed call
  Forwarding --> Answered: the upstream body of a call that is not streamed
  Forwarding --> UpstreamFailed: connect or first byte timeout 504, upstream 5xx, the orchestrator's key refused 502
  Streaming --> Finished: DONE, the usage recorded
  Streaming --> Cancelled: the agent hung up, the upstream request dropped, the usage so far recorded
  Streaming --> TimedOut: idle or total limit, one error event, no DONE
  Answered --> Finished
  Refused --> [*]
  UpstreamFailed --> [*]
  Cancelled --> [*]
  TimedOut --> [*]
  Finished --> [*]
```

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/model-relay/v1",
 "description": "Takes its model from the orchestrator's OpenAI-compatible endpoint for the thread.",
 "required": false}
```

Listed exactly (no other version, no trailing slash, no other case). No `params`. The orchestrator reads the card on **every send** and fails closed.

## 2. Activation and the message

The orchestrator names the URI in the `A2A-Extensions` header and in `message.extensions` of a `SendStreamingMessage` **only when** all hold: the live card (read for this very message) lists the URI; the request
belongs to a thread and carries the thread grant (not the verifier's); a relay is configured (`modelRelay.enabled`, a model list, and the thread-tools key); and `modelRelay.agents` names the agent (default: every
agent). The message metadata under the URI is:

```json
{"https://agents.vymalo.com/a2a/extensions/model-relay/v1": {
  "url": "https://orchestrator.example/model-relay/1b4e28ba-2fa1-11d2-883f-0016d3cca427",
  "token": "<the token of section 3>",
  "expiresAt": "2026-10-11T14:00:00Z",
  "models": [{"id": "fast", "label": "Fast", "contextWindow": 131072}, {"id": "deep", "label": "Deep"}],
  "model": "deep"
}}
```

| Member | Meaning |
|---|---|
| `url` | `modelRelay.publicUrl` plus `/model-relay/<threadId>`. An OpenAI client's base URL is `{url}/v1`. |
| `token` | The token below, **a secret**: the agent's API key for this endpoint, never in its model's context nor its logs. |
| `expiresAt` | The token's `exp`, RFC 3339. |
| `models` | The models this token allows, `id` (the name to send), optional `label` and `contextWindow`. Never an upstream name, endpoint or key. At most 16. |
| `model` | **Optional.** The person's pick for this message: an `id` in `models`. Absent: no pick (see section 5). |

**Every message gets its own token**; an agent keeps using the newest it was given (as for thread-tools). The orchestrator never writes the token to the log, the outbox, a log line or a frame. An agent MUST NOT call
the endpoint unless a message of its task activated the extension, and SHOULD NOT silently fall back to a model of its own when the relay refuses (a budget answer is the person's limit).

## 3. The token

A thread token, as [`thread-tools/v1`](thread-tools-v1/trying-it-2.md#the-token) mints: a compact JWS, HS256, the same key (`THREAD_TOOLS_SECRET`, with its `kid` and rotation), minted by the A2A adapter at the moment it sends, verified by
any replica with no table. The differences are the audience and two claims:

| Claim | Value |
|---|---|
| `aud` | `"model-relay"`. A thread-tools token does not open the relay, and this one does not open thread-tools: the audience is checked. |
| `iss`, `sub`, `job`, `agt`, `caller`, `depth`, `jti`, `iat`, `exp` | As for thread-tools: one thread, one caller (`main` or `ask:<n>`), one message. |
| `mdls` | Required. The ids the token allows (1 to 16, each at most 64 bytes): the configured models the thread owner's roles may use. |
| `mdl` | Optional. The person's pick; always one of `mdls`; only on a `main` token. |

The token is at most 4 KiB (the list is in it). Lifetime `modelRelay.tokenTtlSecs`, default 7200, 60 to 86,400. Verification is thread-tools' list in the same order (size and shape, header, signature, claims,
`iss` and `aud`, time with 30 s of skew, `sub` equal to the thread in the path, the thread exists and the caller is its agent): any failure is `401`, `WWW-Authenticate: Bearer error="invalid_token"`, no detail,
nothing written, nothing forwarded.

## More of this page

These sections are on pages of their own:

- [4. The endpoint](model-relay-v1/4-the-endpoint.md#4-the-endpoint)
- [5. Which model](model-relay-v1/4-the-endpoint-7.md#5-which-model)
- [6. Usage and the budget](model-relay-v1/4-the-endpoint-8.md#6-usage-and-the-budget)
- [7. What is logged](model-relay-v1/4-the-endpoint-10.md#7-what-is-logged)
- [8. The orchestrator and the web](model-relay-v1/4-the-endpoint-10.md#8-the-orchestrator-and-the-web)
- [9. Configuration (proposed keys)](model-relay-v1/4-the-endpoint-13.md#9-configuration-proposed-keys)
- [10. Security](model-relay-v1/4-the-endpoint-14.md#10-security)
- [What the build changes](model-relay-v1/4-the-endpoint-15.md#what-the-build-changes)
- [Conformance](model-relay-v1/conformance.md#conformance)
- [Verified and unverified (2026-10-11)](model-relay-v1/conformance-3.md#verified-and-unverified-2026-10-11)
