---
sidebarTitle: "0120 · A prompt envelope as COSE_Sign1"
---

# ADR 0120 — A prompt envelope may be a `COSE_Sign1` beside the compact JWS

- **Status:** accepted (2026-12-02) by the owner, who allowed additive changes to the orchestrator for the edge route. Amends [ADR 0087](0087-a-signing-app-signs-each-prompt-and-the-orchestrator-refuses-an-unsigned-one.md) decision 1: what counts as an envelope.

## Context

ADR 0087 makes a signing client's prompt carry its signature in `metadata["vymalo.promptSignature"]`. The orchestrator checks that it is there and shaped like a compact JWS, and passes the string on unchanged. It verifies nothing. The platform's signature records have since moved every signature to an untagged `COSE_Sign1` (RFC 9052) as base64url. The agent that receives the envelope (`adam`, in a separate repository) already keeps either form. That repository is not a crate this one can use for the check: its decoder reads the detached request signature, not the person's attached envelope.

## Decision

1. **Two forms, told apart by the dot.** A compact JWS has two dots and base64url has none. A value with a dot is checked as a JWS exactly as before. A value without one is checked as a `COSE_Sign1`.
2. **The profile.** The value is base64url without padding of the untagged array `[protected, {}, p, signature]`:
   - `protected` is a byte string holding `{4: kid, 15: {6: iat, 7: nonce}}`, in that key order, with `kid` and `nonce` of 8 bytes and `iat` an unsigned integer;
   - the unprotected header is the empty map;
   - `p` is attached and has 32 bytes;
   - the signature has 64 bytes.

   The encoding is deterministic: integers and lengths in the shortest form, definite lengths, no tag, no trailing byte. An explicit `alg`, another label, a tag, a detached payload or a wrong length is not the profile.
3. **Shape only.** As for the JWS, no key is looked up and no signature is verified. The verifier behind the model gateway does that. The string is kept and sent byte for byte. A value that is not the profile is the same `403 prompt_signature_invalid` with reason `invalid`.
4. **Size.** The 16 KiB bound of the JWS applies first. A valid envelope is under 400 bytes.
5. **The header is the primary carrier.** The platform's records (ADR-0034, accepted) name the `Prompt-User-Signature` header for the attached envelope. The run route reads it first. `metadata["vymalo.promptSignature"]` of the message stays as the compatibility path. When both are sent and differ, the request is a 400 `prompt_signature_conflict` and nothing is written. When both are sent and equal, there is one envelope. A header sent twice, blank, or not text is refused like a malformed envelope. Only a request that writes the person's words reads the header: an attach, a cancel and a surface action ignore it. The fork and helper-start routes keep their body member for now.
6. **Written from the profile.** The reader is in `orchestrator/crates/prompt-statement/src/cose.rs`, a few dozen lines over `base64`. It uses no code of another project, and its tests build their envelopes by hand.

## Consequences

- A client may send either form, and the orchestrator accepts both. Nothing is removed.
- The statement the orchestrator signs for the agent (ADR 0087) stays a compact JWS. Moving it is a separate decision.
- The profile is the one the platform's records fix today. If it changes, `cose.rs` changes with it.

## Confirmation

- `orchestrator/crates/prompt-statement/src/cose.rs` and `presence.rs`: the unit tests hold the profile and each way out of it.
- `orchestrator/crates/surface-agui/tests/prompt_signature.rs`: a COSE envelope is served and reaches the agent byte for byte, beside the JWS. A profile that is wrong by one length is a 403 and writes nothing. The header alone is served, a header and a different metadata value are a 400, and a bad header is the 403.
