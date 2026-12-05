# A2A extension: prompt statement (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/prompt-statement/v1`
- **Status:** ⚠️ partial · changed 2026-12-03 by the owner's decision of that day: the orchestrator signs **no** statement of its own. It checks the person's device-signed envelope at intake without cryptography and forwards the envelope and its binding. Adam's side (the headers on every model call) follows in adam-rs; the gateway's verifier is not built here.
- **Defined by:** adam-rs (ADR 0077) writes the agent's wire; this page is the orchestrator's side of it. **Used by:** an agent whose model calls are signed or billed per person, adam's coder under `MODEL_AUTH=injector`.
- **Not this:** the extension no longer carries a statement of the orchestrator's. The old `statement` member, the signer behind it and the `promptStatement` configuration section are gone, with no legacy mode ([ADR 0087](../architecture/09-architecture-decisions.md)).

## Purpose

A deployment's model gateway wants to know, for every model call, **which person** the call is for and **which message** of which thread it answers. The agent holds none of that: it sees an A2A message from the orchestrator. The person's device signs each prompt; the orchestrator forwards that signature with the message, and the agent sends it on every model call. The gateway verifies it.

## Who does what

| Side | Does |
|---|---|
| the person's device | signs the prompt: a `COSE_Sign1` envelope whose payload is `p` (see [the prompt signature](agui/inbound-ag-ui-core-input-continued.md)) |
| the orchestrator | checks the envelope at intake **without cryptography** (its shape, `iat`, and `p` against the request as received), keeps it with the message, and writes `metadata[URI]` when the live card lists the URI. It signs nothing |
| the agent | forwards the envelope and the binding on every model call (adam: the `Prompt-User-Signature` and `Prompt-Binding` headers) and changes nothing else |
| the gateway's verifier | checks `SHA-256(binding) == p`, the envelope's `iat`, the device certificate and the signature |

## The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/prompt-statement/v1",
 "required": false}
```

`required` is `false`: an agent that does not list the extension is a plain A2A agent, and the orchestrator then sends **no metadata at all**. The card is read for **every send**, never cached; a card that cannot be read, or lists a different URI, is "not listed" ([ADR 0008](../architecture/09-architecture-decisions.md), fail closed).

The URI is deliberately **not** one of the orchestrator's `KnownExtension`s: the shared prompt-signature contract proposes it, so the client gates on this exact string from the live card rather than on a constant the rest of the system reasons with.

## The activation

The URI goes in the request's `A2A-Extensions` header and in the message's own `extensions`, as for every extension. Only an agent whose live card lists it is ever sent either. No signer or configuration is needed.

## The message

```json
{"metadata": {
   "https://agents.vymalo.com/a2a/extensions/prompt-statement/v1": {
     "user": "<the person's envelope, base64url, byte for byte>",
     "binding": "<base64url of the CBOR preimage of p>"
   }}}
```

- **`user`** is the person's `COSE_Sign1` envelope, byte for byte as the app sent it in `Prompt-User-Signature`.
- **`binding`** is the CBOR array `[agent, content_sha256, msg, props_sha256, thread]` whose SHA-256 is the envelope's `p`. `agent`, `msg` and `thread` are text strings. The two hashes are 32-byte byte strings, each the SHA-256 of the RFC 8785 form of the run request's JSON **as it arrived**. The orchestrator recomputes it at intake, where the request is in hand, and keeps it with the envelope. A gateway that hashes the binding gets `p`, and reads the thread and the message out of it. **Both members or no entry**: the agent refuses an entry that lacks either, so an envelope is never sent alone. Every route that writes a person's words computes the binding, a fork and an edit included (their `p` is defined in [`chat.cstack`](../../orchestrator/schema/chat.cstack), `forkThread`). It does so whether or not the client is listed in `auth.signingClients`. When it cannot be computed, or the envelope's `p` is not the request's, a listed client is refused and any other client's envelope is dropped. A binding is at most 1 KiB (`orch_prompt_envelope::MAX_BINDING_LEN`), which an unknown `resume` interrupt id can exceed: the request is then a `400`, nothing written.
- The entry is **omitted** when the message carries no envelope (a message from a client that does not sign).
- A send the orchestrator starts itself, an ask to another agent and a verification, carries **the envelope and binding of the thread's latest message**, read at the send, because its model calls are the person's. A thread whose latest message carried none sends none, and the gateway then refuses the model call.
- Each message brings its own entry, and the agent replaces what it kept with it: a run that resumes is sent the envelope of its latest message. The orchestrator keeps the envelope and the binding in the job ledger and the outbox row beside the message, never in the event log.

```mermaid
sequenceDiagram
  accTitle: a message whose signed prompt the orchestrator forwards and the gateway verifies
  autonumber
  participant P as Person (signing client)
  participant O as Orchestrator
  participant A as Agent
  participant G as Model gateway
  P->>O: run request, Prompt-User-Signature
  O->>O: recompute p from the request, check iat (403 on a mismatch)
  O->>A: read the live card
  A-->>O: prompt-statement/v1 listed
  O->>A: message, URI activated, metadata[URI] = {user, binding}
  A->>G: model call, Prompt-User-Signature and Prompt-Binding headers
  G->>G: verify binding, iat, certificate, signature
```

```mermaid
stateDiagram-v2
  accTitle: whether a message carries the signed prompt
  [*] --> NotListed: the live card does not list the URI
  [*] --> Listed: the card lists it
  NotListed --> Plain: no metadata, no activation
  Listed --> Plain: the message carries no envelope
  Listed --> Sent: metadata written, URI activated
  Sent --> [*]
  Plain --> [*]
```

## What the orchestrator checks

| Case | Answer |
|---|---|
| the live card does not list the exact URI | no metadata, no activation; the message is sent as a plain A2A message |
| the message carries no envelope, or its binding cannot be computed | the same |
| a client that is not a signing client sends an envelope that is not the request's | the envelope is dropped and the message is served without it |
| the binding is over 1 KiB | `400`, nothing written |
| a signing client's envelope is missing, or is not a `COSE_Sign1` of the profile | `403` `prompt_signature_invalid` at intake, nothing written ([ADR 0087](../architecture/09-architecture-decisions.md), decision 7) |
| the envelope's `p` is not the hash of the request as received | `403` `prompt_signature_invalid` |
| the envelope's `iat` is more than 300 s old | `403` `prompt_signature_expired` |
| the envelope's `iat` is more than 60 s ahead of the clock | `403` `prompt_signature_invalid` |

**What it only passes:** the envelope's own contents. The orchestrator never reads the envelope's signature or its certificate, which is the gateway verifier's job.

**The size limit is unsettled.** The orchestrator accepts an envelope up to **16 KiB** (`orch_prompt_envelope::MAX_ENVELOPE_LEN`), while adam's own limit is **8 KiB** (`adam-model/src/prompt.rs`). An envelope between the two passes intake and then makes adam refuse the whole message. Until one number is chosen, a deployment must keep envelopes under **8 KiB**.

## Security notes

- The orchestrator holds no signing key for this extension.
- The envelope and the binding are in no log line, frame, event or export: their `Debug` shows only a length.
- A signed prompt is reusable inside its run until the gateway's own age limit: the orchestrator adds no replay claim. A compromised agent can reuse it inside its thread until it expires.
- The URI is gated on the live card, read per call: an agent that stops listing it stops receiving the envelope on its next message, with no cache to expire.

## What the build changes

- `orchestrator/crates/agent-a2a/src/prompt_statement.rs`: `offered` (the live card's exact URI) and `entry` (the metadata object).
- `orchestrator/crates/agent-a2a/src/client.rs`: the one place the entry is written when the card lists it.
- `orchestrator/crates/prompt-envelope`: the shape and `iat` of the envelope, `p` and its preimage, and the intake check.
- `orchestrator/crates/core/src/prompt_signature.rs`: `SignedPrompt { envelope, binding }`, carried from intake to the agent's request.
- `orchestrator/crates/core/src/extension.rs`: `PROMPT_STATEMENT_EXTENSION`, deliberately not a `KnownExtension`.
- Removed: the `PromptSigner` port and its testkit, the static signer crate, the compact JWS form, the `vymalo.promptSignature` metadata carrier and the `promptStatement` configuration section (a file that still has it is refused).

## What a build is tested for

`orchestrator/crates/agent-a2a/tests/prompt_signature.rs`: the entry is `{user, binding}` when the card lists the URI and the message carries an envelope; an unlisted card gets no metadata and no activation; a message with no envelope gets none; no signer is needed. `orchestrator/crates/prompt-envelope/tests`: the shared vectors of `p`, a JSON and a CBOR run body giving one hash, and the `iat` window.

## Verified and unverified

- *Verified 2026-12-03*: the entry shape and the activation, on the A2A client's own tests.
- *Verified 2026-12-03*: `p` and its preimage match the shared vectors (`orchestrator/crates/prompt-envelope/tests/vectors/envelope-p.json`).
- *Unverified:* that a real gateway's verifier accepts what this build forwards, and adam's `Prompt-Binding` header, which is adam-rs's change.
