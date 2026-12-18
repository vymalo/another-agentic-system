# AG-UI binding: Reasoning (10 of 10)

[All parts](../reasoning.md)

## Inbound: AG-UI → core input

**The prompt signature is a `COSE_Sign1` in a header.** The run route reads the person's envelope from the
`Prompt-User-Signature` header and from nowhere else ([ADR 0120](../../../architecture/09-architecture-decisions.md); the owner's
decision of 2026-12-03). The value is base64url without padding. Its bytes are the untagged array `[protected, {}, p, signature]`.
`protected` holds `{4: kid, 15: {6: iat, 7: nonce}}`, with `kid` and `nonce` of 8 bytes. `p` is attached and has 32 bytes. The
signature has 64 bytes. The encoding is deterministic CBOR. The orchestrator checks the shape, the `iat` window and `p` against the
request as it arrived, and passes the string on unchanged. A header that is sent twice, blank or not text, or a value that is not
that profile, is a `403 prompt_signature_invalid`. An attach, a cancel and a surface action never read it.
