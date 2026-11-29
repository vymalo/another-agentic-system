# A2A extension: prompt statement (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/prompt-statement/v1`
- **Status:** ⚠️ partial · proposed 2026-11-25 (the owner's words in [ADR 0087](../decisions/0087-a-signing-app-signs-each-prompt-and-the-orchestrator-refuses-an-unsigned-one.md), the note of 2026-11-25); **adam's side is built** (adam-rs ADR 0077: the statement and the person's envelope go to every model call as headers, listed when `MODEL_AUTH=injector` or a turn key is set) and **the orchestrator's side is built** (ANR-1425, 2026-11-28: the A2A client builds and signs the statement at send time, activates the URI and carries the person's envelope). Proven on the A2A client's own tests and **not against a real gateway's verifier**; the statement's `user` is `null` today (the claims are computed at intake, ANR-903, and not carried to the send path yet); the signer built is the test one, `prompt-signer-static`.
- **Defined by:** adam-rs (ADR 0077) writes the wire; this page is the orchestrator's side of it. **Used by:** an agent whose model calls are signed or billed per person — adam's coder under `MODEL_AUTH=injector`.
- **Not this:** the person's signed prompt ([ADR 0087](../decisions/0087-a-signing-app-signs-each-prompt-and-the-orchestrator-refuses-an-unsigned-one.md), decision 2) is the envelope their signing app made. It rides **beside** the statement, as `user`, and the statement's own `user` member is the orchestrator's attestation of those claims, not the envelope.

## Purpose

A deployment's model gateway wants to know, for every model call, **which person** the call is for, **which client** their token was issued to, and **which message** of which thread it answers — and to be able to check that the text it is billed for is the text that was sent. The agent holds none of that: it sees an A2A message from the orchestrator. So the orchestrator signs a statement of the call's own facts and sends it with the message, and the agent forwards it on every model call.

## Who does what

| Side | Does |
|---|---|
| the orchestrator | builds the statement **at send time** (only the adapter holds `content_sha256`, the A2A ids and the resolved agent), signs it with the configured signer, activates the URI and writes `metadata[URI]` |
| the agent | forwards the statement and the person's envelope on every model call (adam: the `Prompt-Statement` and `Prompt-User-Signature` headers) and changes nothing else |
| the gateway's verifier | checks the signature against the chain, the `aud`, the expiry, `content_sha256` against the body it received, and the claims |

## The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/prompt-statement/v1",
 "required": false}
```

`required` is `false`: an agent that does not list the extension is a plain A2A agent, and the orchestrator then sends **no metadata at all** — never an unsigned statement. The card is read for **every send**, never cached; a card that cannot be read, or lists a different URI, is "not listed" ([ADR 0008](../decisions/0008-platform-integration-via-a2a-extension.md), fail closed).

The URI is deliberately **not** one of the orchestrator's `KnownExtension`s: the shared prompt-signature contract proposes it, so the client gates on this exact string from the live card rather than on a constant the rest of the system reasons with.

## The activation

The URI goes in the request's `A2A-Extensions` header and in the message's own `extensions`, as for every extension. Only an agent whose live card lists it is ever sent either.

## The message

```json
{"metadata": {
   "https://agents.vymalo.com/a2a/extensions/prompt-statement/v1": {
     "statement": "<compact JWS>",
     "user": "<the person's envelope, byte for byte>"
   }}}
```

- **`statement`** is a compact JWS, payload attached, header `{"alg":"EdDSA","typ":"prompt-statement/v1","x5c":[...]}`. Its payload is the call's facts: `aud` (the deployment's model-gateway origin, from the configuration), `iat`, `exp`, `jti`, `src` (what started the run: `chat`, `resume`, …), `sub` (the credential's token subject — an opaque subject the issuer assigned, **never** the owner key, which is normally the e-mail; a credential that names none gets no statement, ANR-1429), `azp` (the client their token was issued to, `""` for a token with no client), `thread`, `agent`, `a2a {contextId, messageId}` and `content_sha256` — the hash of the message's parts **exactly as they go on the wire**. `exp` never exceeds a day and **never the leaf certificate's `notAfter`**; a signer that reports no `notAfter` refuses the statement rather than guessing a lifetime, and the verifier checks the leaf's validity as well.
- **`user`** is the person's envelope, byte for byte, and is **omitted** when the message carries none (a message from the orchestrator itself, or from a client that does not sign). The statement's own `user` member is `null` today: see the status line.
- **`content_sha256`** binds the statement to the parts, so a gateway that hashes the text it received can refuse a body that was changed in flight.
- A first message of a conversation names no `contextId` ([ADR 0055](../decisions/0055-the-agent-assigns-the-a2a-context.md)): the statement says what the message carried, which is the empty string, and the agent's own context is not in it.

```mermaid
sequenceDiagram
  accTitle: a message whose statement the orchestrator signs and the gateway verifies
  autonumber
  participant P as Person (signing client)
  participant O as Orchestrator
  participant A as Agent
  participant G as Model gateway
  P->>O: message, signed prompt envelope
  O->>O: check the envelope at intake (403 on a mismatch)
  O->>A: read the live card
  A-->>O: prompt-statement/v1 listed
  O->>O: build the statement from the parts, sign it
  O->>A: message, URI activated, metadata[URI] = {statement, user}
  A->>G: model call, Prompt-Statement and Prompt-User-Signature headers
  G->>G: verify chain, aud, exp, content_sha256, claims
```

```mermaid
stateDiagram-v2
  accTitle: whether a message carries a statement, and what happens when it cannot be signed
  [*] --> NotListed: the live card does not list the URI
  [*] --> Listed: the card lists it and a signer is configured
  NotListed --> Plain: no metadata, no activation
  Listed --> Renewing: the signer has no certificate it may use
  Renewing --> Listed: the certificate is renewed (the message waited)
  Listed --> Signed: statement built and signed
  Signed --> Sent: metadata written, URI activated
  Listed --> Refused: the statement cannot be built, or the signer failed
  Refused --> [*]: NotSent, never sent without the statement
  Sent --> [*]
  Plain --> [*]
```

## What the orchestrator checks

| Case | Answer |
|---|---|
| the live card does not list the exact URI | no metadata, no activation; the message is sent as a plain A2A message |
| no signer is configured (`promptStatement` absent) | the same: nothing is signed and nothing is sent, even to an agent that lists the URI |
| the signer is renewing its certificate (`Unavailable`) | the message **waits**: a retryable error, so the dispatcher retries the row rather than dropping the person's words for a certificate that is about to be there |
| the statement cannot be built, or the signer failed | `NotSent`: the message is never sent without the statement it should carry |
| the person's envelope does not match the claims made at intake | `403` at intake, nothing signed and nothing sent ([ADR 0087](../decisions/0087-a-signing-app-signs-each-prompt-and-the-orchestrator-refuses-an-unsigned-one.md), decision 2) |

**What it only passes:** the envelope's own contents. The orchestrator checks presence and the claims' consistency at intake; it never reads the envelope's signature, which is the gateway verifier's job.

**The size limit is unsettled.** The orchestrator accepts an envelope up to **16 KiB** (`orch_prompt_statement::presence::MAX_ENVELOPE_LEN`), while adam's own limit is **8 KiB** (`adam-model/src/prompt.rs`). An envelope between the two passes intake and then makes adam refuse the whole message — a message that should be delivered is lost, and the person sees a failed run. Until one number is chosen (the lower one is the safe default), a deployment must keep envelopes under **8 KiB**; the fix is an amendment that makes the orchestrator refuse above adam's bound, with the error naming the limit.

## Security notes

- The statement is signed with the deployment's key; its errors hold a fixed sentence and **no key, token, URL or envelope**, and `SignedStatement`'s `Debug` shows only its length.
- A statement that should be there is never replaced by an unsigned message: the failure modes are "wait" and "not sent", never "sent without it".
- Only the statement's own facts are in it. The mode's prompt, the message's text and the person's envelope are not copied into any log line, frame or event: what the orchestrator records is that it sent a statement, never its bytes.
- The URI is gated on the live card, read per call: an agent that stops listing it stops receiving statements on its next message, with no cache to expire.

## What the build changes

- `orchestrator/crates/agent-a2a/src/prompt_statement.rs`: `offered` (the live card's exact URI), `entry` (build, attest, sign, and the metadata object) and the boxed `Sign` handle the composition keeps.
- `orchestrator/crates/agent-a2a/src/client.rs`: the signer the composition passes in, and the one place the entry is written when the card lists it.
- `orchestrator/crates/ports/src/agent.rs`: `SendRequest.prompt: Option<PromptRequest>` and the `azp` and `sub` the intake received, carried from the commit to the dispatcher in the outbox payload (`.client`, `.subject`) and **never** in the log.
- `orchestrator/crates/core/src/extension.rs`: `PROMPT_STATEMENT_EXTENSION`, deliberately not a `KnownExtension`.
- The configuration: `promptStatement { aud, signer, static { key, chain } }`, off by default ([ADR 0087](../decisions/0087-a-signing-app-signs-each-prompt-and-the-orchestrator-refuses-an-unsigned-one.md)); the test signer needs the binary's `prompt-signer-static` feature and is refused under `server.environment: production`.

## What a build is tested for

`orchestrator/crates/agent-a2a/tests/prompt_statement.rs`: the statement is built from the parts actually sent and signed by the configured key; an unlisted card gets no metadata and no activation; no signer means nothing is signed even when the card lists it; a renewing signer waits and a failed one refuses; the envelope rides beside the statement and no event or frame holds either.

**Built (ANR-1540):** [`dev/prompt-statement-e2e.sh`](../../dev/prompt-statement-e2e.sh) on the **real adam image** with `MODEL_AUTH=injector` pointed at a mock injector (`dev/mock-injector/`, `GET /__journal`) that journals the headers it receives: the model call carries `Prompt-Statement` (whose payload names the person, the client, the thread, the agent, `src: chat`, the configured `aud` and a 32-byte `content_sha256`) and `Prompt-User-Signature` equal to the person's envelope, every model call of the run carries it, `mock-coder` (whose card does not list the extension) gets no `A2A-Extensions` naming it and no metadata, and the statement is in no orchestrator log line, frame or export. It starts with `docker compose -f compose.yaml -f dev/compose.prompt-statement.yaml --profile app up -d --build --wait` (the coder on the injector, the orchestrator built with `prompt-signer-static`).

## Verified and unverified

- *Verified 2026-11-28*: the orchestrator builds and signs the statement at send time, activates the URI and writes `metadata[URI] = {statement, user?}` only when the live card lists the exact URI (`orchestrator/crates/agent-a2a/src/prompt_statement.rs`, `client.rs`; merged as `a8b5b69c`).
- *Verified 2026-11-28*: the statement's members and the `exp` bound are `orch_prompt_statement::Statement`/`statement_exp`; `content_sha256` is `hash_of` the parts as sent; the signer port, `prompt-signer-static` and `NoPromptSigner` are in `orchestrator/crates/ports` and `orchestrator/crates/prompt-signer-static`.
- *Verified 2026-11-28*: the envelope limit is 16 KiB here (`orch_prompt_statement::presence::MAX_ENVELOPE_LEN`) and 8 KiB in adam (`adam-model/src/prompt.rs`) — the disagreement above.
- *Verified 2026-11-28 (ANR-1540)*: `dev/prompt-statement-e2e.sh` on the app profile, against the real coder (`sha-5883708`, `MODEL_AUTH=injector`, its card listing the URI) and the mock injector: the model call carried `Prompt-Statement` and `Prompt-User-Signature`, the payload's `sub`, `azp`, `thread`, `agent` (`adam`, the card's name), `src`, `aud` and `content_sha256` were the run's, every model call carried it, an unlisted card got neither the header nor the metadata, and no log line, frame or export held the statement. 24 checks, passed.
- *Unverified:* that a real gateway's verifier accepts a statement this build signs (no live verifier has been run), and the envelope-size fix, which is not built.
