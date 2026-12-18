# API at a glance

| Item | What |
|---|---|
| `LeafConfig` | where the leaf comes from: `None` (default), `Issuer { url, audience, token_path }` or `Files { chain, key }`; built by the binary from `leaf` ([reference](../../../../docs/api/config/agents/leaf.md)) |
| `Signing::start(&LeafConfig)` | asks the source at once, then at two thirds of each leaf's life with a new key and a backoff after failure, while the runtime lives. `None` for `LeafConfig::None`. Needs a tokio runtime |
| `Signing::ready()` | true while a leaf is held and has not ended; the binary's `/readyz` follows it (`App::set_leaf_probe`) |
| `Signing::signer()` | a `CallSigner` over the current leaf; `LeafError::NoLeaf` before the first, `LeafError::Expired` after the last ended |
| `sign_call(&Signing, ttl, method, url, content_type, body)` | one call signed on the compact signed wire: a single message when the body is at most `MESSAGE_MAX` (4096) bytes, else a stream of `STREAM_CHUNK` (16 KiB) chunks with a head for `Stream-Header`. The path is signed, the query not; `exp` is `ttl` from now (`CALL_TTL` 60 s) and never past the leaf's end; a fresh nonce each call. No valid leaf: `SignError::NoLeaf`, nothing signed |
| `forbid_memory_dumps()` | `PR_SET_DUMPABLE` 0 on Linux: no core file, no reader of the process's memory. The binary calls it first in `main` |

Next: [The key and tests](key-tests.md).
