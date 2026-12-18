# A2A extension: signed turns (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/signed-turns/v1`
- **Status:** 🚧 planned · **proposed (2026-11-27), card ANR-996; nothing is built on either side.** The agent's half is decided
  ([adam-rs ADR 0068](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0068-adam-signs-its-own-history.md),
  accepted 2026-11-22, slice T4) and **not built**; the orchestrator reads no row. This page and
  [ADR 0111](../architecture/09-architecture-decisions.md) are
  the orchestrator's side, **proposed, with no owner decision yet**. The scenario is ANR-914's `dev/signed-turns-real-e2e.sh`, *unbuilt*.
- **Defined by:** adam-rs writes the rows and their signatures; this system writes what a client does with them.
  **Used by:** agents that sign their own history (adam, when the deployment turns it on), and the orchestrator.
- **Not this:** the prompt a person signs ([ADR 0087](../architecture/09-architecture-decisions.md)),
  the prompt statement and a run's certificate ([ADR 0101](../architecture/09-architecture-decisions.md)),
  or [`signed-tool-requests-v1.md`](signed-tool-requests-v1.md). They are other keys and other `typ`s.

## Purpose

adam signs each assistant message and each tool result it commits, and refuses any history that comes back to it with a
turn that is forged, out of place or signed by a key it does not accept. This extension hands a **client** the same rows.
The client **compares** what it shows with them: the final message text against the last assistant row, and each tool step's
output against its tool row. A match is marked verified; a mismatch, refused rows or no rows is marked unverified, and is
never presented as the agent's verified content. The client may also send the rows back to continue from them (a fork). An
agent that does not list the extension is a plain A2A agent and works as before.

## Who does what

```mermaid
sequenceDiagram
  accTitle: Interaction: who does what
  accDescr: A sequence diagram, between Orchestrator, Agent (adam).
  autonumber
  participant O as Orchestrator
  participant A as Agent (adam)
  O->>A: read the card (live)
  A-->>O: signed-turns/v1 listed, params with the turn key set
  O->>A: message, URI in A2A-Extensions and message.extensions
  A->>A: work the task, sign each turn at commit
  A-->>O: the task, its agent message with metadata[URI] holding the rows
  O->>O: verify each row against the card's key set and compare it with the message and steps
  alt every row verifies
    O->>O: store the rows with the message
  else a row fails
    O->>O: refuse the rows, log the reason, mark the message unverified
  end
  Note over O,A: later, a fork of the thread
  O->>A: first message of the fork, URI activated, metadata[URI] holding one run's rows cut at the fork point
  A->>A: verify under the source run, sign again under the new run
  A-->>O: the new task, new rows
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: who does what
  accDescr: A state diagram with 12 states: Unlisted, Listed, Plain, Activated, Received, NoRows, Verified, Unverified, Refused, Stored, SentBack, Continued.
  [*] --> Unlisted: the card lists no signed-turns/v1
  [*] --> Listed: the card lists it, params well formed
  Unlisted --> Plain: plain A2A, no activation, no rows
  Listed --> Activated: the URI is sent with a message
  Activated --> Received: the task's agent message carries rows
  Activated --> NoRows: the agent sent none
  Received --> Verified: every row passes and matches the message and steps
  Received --> Unverified: rows pass but the text or a step differs
  Received --> Refused: a row fails, reason logged
  Verified --> Stored: kept with the message, never in a frame
  Stored --> SentBack: a fork carries the rows up to its point
  SentBack --> Continued: adam verifies and signs again under the new run
  SentBack --> Plain: adam refuses with -32602, the fork continues as text
  Refused --> Unverified: the message and its steps are shown as unverified
  Unverified --> Plain
  NoRows --> Unverified: the agent listed the URI and sent none
  Plain --> [*]
  Continued --> [*]
```

## The card

The agent lists the URI only when its deployment turns signed turns on. The `params` are **this page's proposal**: adam has
not built its card entry (ADR 0068 says only that the card lists the URI and its JWKS the turn keys). They are adam's own
`KeySet` JWKS form (`crates/adam-core/src/turn/key_set.rs`, `from_jwks` and `to_jwks`), so adam's `to_jwks` output is the
entry as it is:

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/signed-turns/v1",
 "required": false,
 "params": {"keys": [{"kty": "OKP", "crv": "Ed25519", "kid": "vault:turn-key#v2", "x": "<public key>"}],
            "revoked": ["vault:turn-key#v1"]}}
```

- `keys` is a list of Ed25519 public keys (RFC 7517); a member `d` makes the set invalid. Each `kid` is the key's reference
  `vault:<name>#v<n>` (adam ADR 0068, decision 7; the form is [ADR 0083](../architecture/09-architecture-decisions.md)'s,
  amended 2026-11-21), **or the key's RFC 7638 thumbprint when `TURN_SIGNING_KEY_ID` is unset**. During a rotation the set
  holds the previous version too; a key stays in the set after its private half is gone, so older rows verify.
- `revoked` is the list of ids no longer accepted. A row signed by one is refused wherever it appears.
- These are the **turn keys**, not the card's own signing key and not the prompt-statement keys.
- **A run certificate is outside v1.** adam's header may carry `x5c` (a certificate chain, `KeyIdentity::Certificate`, adam
  ADR 0068 amended 2026-11-25), and ADR 0101 gives a run an in-memory key with a leaf of its own. v1 looks the `kid` up in
  this set and **does not trust `x5c`**: a row signed that way whose `kid` is not in the set is refused `unknown_key`. Verifying
  it against the agents intermediate, with the leaf's run equal to `run` and its person equal to the thread's owner, is
  [ADR 0111](../architecture/09-architecture-decisions.md) open question 4.
- The orchestrator reads the card live on every send and never caches the set. A card whose `params` do not have this shape
  is read as "not listed". A deployment may also pin the agent's turn keys in its configuration (key name open, ADR 0111
  question 2); a pinned set wins over the card.

## Activation

The URI goes in `A2A-Extensions` and in `message.extensions`, on a message to an agent whose live card lists it. The
orchestrator never activates it for an agent that does not.

## The rows

The task's agent message carries `metadata[URI]`. Every member beyond adam's own (`run`, `cnv`, `idx`, `prv` and the rows) is
a **proposal to put to adam for T4**:

```json
{"run": "<task id>", "cnv": "<base64url sha-256 of the conversation id>", "idx": 12, "prv": "<chain hash before idx 12>",
 "statement": "<adam-turns/v1 detached JWS over {run, cnv, len, chain}>", "source": "<source context id, on a fork>",
 "rows": [ {"role": "assistant", "content": "...", "extra_content": {"adam": {"turn_signature": "<header>..<signature>"}}},
           {"role": "tool", "content": "...", "extra_content": {"adam": {"turn_signature": "<header>..<signature>"}}} ]}
```

From adam's ADR 0068 (decisions 2 and 3), **verified 2026-11-27** against adam-rs `origin/main` `6fe56423`
(`docs/decisions/0068-adam-signs-its-own-history.md`, `crates/adam-core/src/turn/form.rs`, `chain.rs`, `key_set.rs`):

| Part | Value |
|---|---|
| Where a signature is | `extra_content.adam.turn_signature` of the row, on an assistant row and a tool row. A person's row is chained, not signed |
| The form | a compact JWS with a **detached payload** (RFC 7515 appendix F): `BASE64URL(header)..BASE64URL(signature)` |
| The header | the RFC 8785 canonical JSON of `alg` (`EdDSA`), `kid`, `typ` (`adam-turn/v1`) and an optional `x5c`; no other member, and any other encoding of it is refused (`form.rs`, `read_header`) |
| The payload, never sent | the RFC 8785 canonical JSON of `{typ, run, cnv, idx, prv, msg}` |
| `run` | the run that committed the turn, as the UUID text. **It is the A2A task id** (adam-rs `crates/adam-a2a-runtime/src/backend.rs:52`) |
| `cnv` | the base64url (no padding) SHA-256 of the run's conversation id, or of the run's own id text when it has none |
| `idx` | the row's position in the transcript, an unsigned 32-bit integer |
| `prv` | the chain hash before the row, base64url without padding |
| `msg` | the row as stored, without its `extra_content.adam` member |
| The chain | `h(-1) = SHA-256(JCS({typ: "adam-chain/v1", run, cnv}))` (`chain.rs`), `h(i) = SHA-256(h(i-1) ‖ SHA-256(JCS(row i)))` over **every** row, a person's included, each with its `adam` member; `prv` of row `i` is `h(i-1)` |

**What the proposed shape requires of adam, to be put to it for T4:**

- The rows are **every committed row of the run, a person's rows too** (steer/v1 inserts them), so the whole chain is
  recomputable from the rows alone. Whether adam does this is *unverified*.
- A **statement**: a detached JWS (the same header rules and keys) over `{typ: "adam-turns/v1", run, cnv, len, chain}`, with
  `len` the run's row count and `chain` the hash `h(len-1)`. The chain alone cannot show that the last rows were dropped,
  since a prefix of a valid chain is valid, and the orchestrator cannot check `adam-head/v1`, which signs the whole state
  document. **Once the card lists the URI the statement is required.**
- Whether a task's message carries the **whole transcript, signed again under this task's run** (adam ADR 0068, decision 5)
  or only the rows this task committed is *unverified until T4*.

## More of this page

These sections are on pages of their own:

- [What the orchestrator checks](signed-turns-v1/what-the-orchestrator-checks.md)
- [The checks, continued](signed-turns-v1/what-the-orchestrator-checks-2.md)
- [Refusals](signed-turns-v1/refusal-and-mark.md)
- [The mark](signed-turns-v1/the-mark.md)
- [What is stored and what travels](signed-turns-v1/stored-and-travels.md)
- [A fork](signed-turns-v1/fork.md)
- [Security notes](signed-turns-v1/security-notes.md)
- [What the build changes](signed-turns-v1/what-the-build-changes.md)
- [Conformance](signed-turns-v1/conformance.md)
- [Mock-agent checks](signed-turns-v1/checked-against.md)
- [Checked in adam-rs](signed-turns-v1/checked-in-adam.md)
