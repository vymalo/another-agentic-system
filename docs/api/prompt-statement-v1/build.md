# Prompt statement (v1): the build

Part of [A2A extension: prompt statement (v1)](../prompt-statement-v1.md).

## What the build changes

- `crates/agent-a2a/src/prompt_statement.rs`: `offered` (the live card's exact URI) and `entry` (the metadata object).
- `crates/agent-a2a/src/client.rs`: the one place the entry is written.
- `crates/prompt-envelope`: the envelope's shape and `iat`, `p` and its preimage, the intake check.
- `crates/core/src/prompt_signature.rs`: `SignedPrompt { envelope, binding }`, carried from intake to the agent's request.
- `crates/core/src/extension.rs`: `PROMPT_STATEMENT_EXTENSION`, not a `KnownExtension`.
- Removed: the `PromptSigner` port and testkit, the static signer crate, the compact JWS form and the `vymalo.promptSignature` carrier. The `promptStatement` section is removed too, and a file that still has it is refused.

## Tests and verification

`crates/agent-a2a/tests/prompt_signature.rs` checks that the entry is `{user, binding}` when the card lists the URI and the message has an envelope. An unlisted card or an unsigned message gets none. `crates/prompt-envelope/tests` hold the shared vectors of `p`, a JSON and a CBOR body giving one hash, and the `iat` window.

- *Verified 2026-12-03:* the entry shape and activation on the A2A client's tests; `p` and its preimage against the shared vectors (`envelope-p.json`).
- *Unverified:* that a real gateway's verifier accepts what this build forwards, and adam's `Prompt-Binding` header (adam-rs's change).
