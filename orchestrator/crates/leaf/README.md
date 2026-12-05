# orch-leaf

The orchestrator's own signing leaf ([ADR 0126](../../../docs/architecture/09-architecture-decisions.md), adam-rs ADR 0110): a
certificate of kind `orchestrator` for a key that the process makes in memory, and the signing of the calls it makes in its own name.
It is a thin layer over the public `adam-leaf` and `adam-cose-stream` crates, so that the orchestrator's crates share one holder.

| Item | What |
|---|---|
| `LeafConfig` | where the leaf comes from: `None` (the default), `Issuer { url, audience, token_path }` or `Files { chain, key }`. Built by the binary from `leaf` of the configuration file ([reference](../../../docs/api/config/agents.md#leaf)) |
| `Signing::start(&LeafConfig)` | the holder, started: it asks the source at once, then at two thirds of each leaf's life with a new key and a backoff after a failure, for as long as the runtime lives. `None` for `LeafConfig::None`. Must run inside a tokio runtime |
| `Signing::ready()` | true while a leaf is held and has not ended. The binary's `/readyz` follows it (`App::set_leaf_probe`) |
| `Signing::signer()` | a `CallSigner` over the current leaf, or `LeafError::NoLeaf` before the first leaf and `LeafError::Expired` after the last one ended |
| `sign_call(&Signing, ttl, method, url, content_type, body)` | one call signed on the compact signed wire: a single message when the body is at most `MESSAGE_MAX` (4096) bytes, else a stream of `STREAM_CHUNK` (16 KiB) chunks with its head for the `Stream-Header` header. The path is signed, the query is not; `exp` is `ttl` from now and never past the leaf's end; each call has a fresh nonce. `CALL_TTL` is 60 seconds. With no valid leaf it returns `SignError::NoLeaf` and nothing is signed |
| `forbid_memory_dumps()` | `PR_SET_DUMPABLE` 0 on Linux: no core file, no reader of the process's memory. The binary calls it first in `main` |

## The key

The key is made in memory by `adam-leaf` (Ed25519), never written to a file or to the environment, and has no accessor for its private
half. A log line names the `kid`, never a key, a token or a body. The `files` source is for tests and for operators with their own
tooling: it reads a key from a file, so a deployment uses `issuer`.

## Where it sits

Depends on `adam-leaf` and `adam-cose-stream` (git dependencies on `vaam-apps/adam-stream`, pinned by full commit sha beside the adam-rs crates),
`base64`, `url`, `thiserror`, `tokio` and `tracing`; on no other crate of the workspace. Used by
[`orch-model-openai`](../model-openai/README.md), which signs each utility model call with it, and by the binary.

## Tests

`cargo test -p orch-leaf`: a call signed as a single message and as a stream verifies with `adam_cose_stream` under the leaf's key, and
fails under another key, path or method; each call has a fresh nonce; `exp` never passes the leaf's end; a missing or ended leaf is not ready
and signs nothing; and after a start from memory no private key is in the environment or on disk. The feature `testkit` has `TestLeaf`
(a key and a certificate written by hand, for the `files` source) and an in-memory source, for the tests of the crates that sign.
