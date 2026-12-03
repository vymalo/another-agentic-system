# orch-prompt-envelope

The person's prompt envelope, as the orchestrator checks and forwards it ([ADR 0087](../../../docs/architecture/09-architecture-decisions.md),
the owner's decision of 2026-12-03). A signing client's device signs each prompt: a `COSE_Sign1` whose payload is
`p = SHA-256(CBOR[agent, content_sha256, msg, props_sha256, thread])`. The orchestrator signs nothing of its own and
does **no cryptography**: it checks the envelope's shape and `iat`, recomputes `p` from the request as it arrived, and
forwards the envelope with the preimage of `p` (the *binding*). The model gateway's verifier does the rest.

**Pure**: no I/O, no async, no clock (the caller gives `now`). **It never verifies a signature.**

## Where it sits

Depends on `serde_json`, `sha2`, `base64`, `thiserror` and `ryu-js` (ECMAScript's printing of numbers), and, for its tests only, on `ciborium`; on no
crate of the workspace. [`orch-api`](../api/README.md) and [`orch-surface-agui`](../surface-agui/README.md) call it at
intake; [`orch-core`](../core/README.md) carries the result as `SignedPrompt`.

## API at a glance

| Item | What |
|---|---|
| `Received { thread, agent, msg, content, forwarded_props }` | the person's message as the route received it: `agent` as sent and percent-decoded once, `content` the member exactly as received, `forwarded_props` `None` (or JSON `null`) when the request has none |
| `Binding::of(&Received)` | the CBOR array whose hash is `p`; `.p()` is the 32-byte hash, `.as_bytes()` the preimage, `.to_b64u()` its base64url form (what the entry of `prompt-statement/v1` carries); `Binding::from_bytes` takes one back. `Debug` shows the length |
| `check_presence(Option<&str>, &Received, now)` | the intake check: the envelope is present, at most `MAX_ENVELOPE_LEN` bytes and an untagged `COSE_Sign1` of the platform's profile; its `iat` is at most `MAX_AGE_SECS` (300) old and at most `MAX_AHEAD_SECS` (60) ahead; and its `p` equals the binding's. Returns `Checked { envelope, binding }`, the received `&str` itself (never a re-encoded copy) and the binding it is forwarded with, or a `PresenceError`. `Debug` of `Checked` shows lengths and never the envelope |
| `MAX_BINDING_LEN` | 1,024: the most bytes of preimage that are forwarded (the gateway refuses more); a caller that finds a longer one refuses the request and sends no envelope. `PresenceError::Unbound` is the refusal of a request with nothing to bind |
| `PresenceError::{Missing, Malformed, Mismatch, Unbound, Expired, Ahead}` | `.code()` is `prompt_signature_invalid`, except `Expired` (`prompt_signature_expired`); `.client_reason()` is `invalid` or `expired`; `.log_reason()` names the case for the log, never for the response. No variant holds a value of the request |
| `requires_signature(&[String], Option<&str>)` | **who must sign**, from the deployment's `auth.signingClients` and the token's client: an empty list asks nobody; `None` (the proxy header, an MCP static token) is never a signing client's; `Some("")` is the token-with-no-client sentinel and **is** one; another id is one only when the list names it, compared exactly |
| `canonical(&Value)`, `hash_of(&Value)`, `props_hash(Option<&Value>)`, `sha256(&[u8])` | RFC 8785 (members by UTF-16 code units, §3.2.2.2 escapes, ECMAScript numbers) and the raw SHA-256 of it; `props_hash` of none is the hash of `{}` |

## Tests

`cargo test -p orch-prompt-envelope`:

* `tests/binding.rs`: the shared vectors of `p` ([`tests/vectors/`](tests/vectors/README.md)), the `jcs-edges` case included (its JCS strings and hashes); a JSON and a CBOR run body
  give one props hash and one `p`; each member of the request changed once changes `p`.
* `tests/intake.rs`: the `iat` window (300 s old, 60 s ahead), a `p` that is not the request's, a malformed envelope, the
  error codes and reasons, that `Debug` of a checked envelope holds no value, and who must sign.
* `tests/jcs.rs`: members sorted by UTF-16 and not by code point, the escapes, nesting, the number samples of RFC 8785
  appendix B and numbers as a request parses them, and the hash form.
* `src/envelope.rs`: an envelope as a `COSE_Sign1` of the platform's profile, and each way out of it.
* The doctest of `src/lib.rs`: a binding built, and changed once its content is.
