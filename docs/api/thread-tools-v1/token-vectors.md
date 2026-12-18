# Thread tools: token known-answer vectors

Part of [the token](token.md).

A fixed key, claims and time give exactly these bytes. They were computed with an implementation that shares no code with the orchestrator (Python `hmac`, `hashlib`, `base64`, 2026-10-01, verified), and `crates/thread-token/tests/vectors.rs` pins the same strings. Moving a byte is a change of this contract, a `v2` URI, not an edit. The key is the bytes of the string as written (64 hex characters, as `openssl rand -hex 32` gives). `kid` is the first 16 hex characters of its SHA-256; header and claims are compact JSON in the order shown. The signature is HMAC-SHA-256 over the first two segments with the dot.

**These are test vectors, not credentials.** Each token is signed with the made-up key printed beside it, names a made-up thread, agent and message, and expired the day it was written. No deployment holds these keys. A secret scanner reports each as a JWT: that is what a vector is. Never use these keys; `openssl rand -hex 32` gives a real one.

More: [vector 1](token-vector-main.md).
