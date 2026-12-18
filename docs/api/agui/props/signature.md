# Prompt signature: the header

The run route reads the person's envelope from the `Prompt-User-Signature` header and nowhere else (ADR 0087, ADR 0120). It covers the run's **new user message**, or the `resume` entry that carries an answer. The JWS form and the `metadata` member `vymalo.promptSignature` are gone: a body that carries it is read as any other unknown member (ignored).

The value is an untagged `COSE_Sign1` `[protected, {}, p, signature]`, base64url without padding, at most 16 KiB, in deterministic CBOR:

- `protected` holds `{4: kid, 15: {6: iat, 7: nonce}}`, with `kid` and `nonce` of 8 bytes.
- `p` is attached, 32 bytes.
- The signature is 64 bytes.

`p = SHA-256(CBOR[agent, content_sha256, msg, props_sha256, thread])`, recomputed from the request **as it arrived**:

- `agent` is the `agentId` path segment, percent-decoded once, before an alias is resolved.
- `thread` is `threadId` as written.
- `msg` is the message id (for an answer, the `interruptId`).
- `content_sha256` hashes the message's `content` (for an answer, the whole `payload`).
- `props_sha256` hashes `forwardedProps` (`{}` when none).

Each hash is the SHA-256 of the RFC 8785 form of the JSON as it arrived, members AG-UI does not define included. A CBOR body is converted to JSON first, so a JSON and a CBOR body of one request give one `p`.

The orchestrator does no cryptography here: it checks the shape, the `iat` and `p`, and passes the string on unchanged. [Checks and refusals](signature-check.md).
