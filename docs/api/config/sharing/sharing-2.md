# The orchestrator's configuration file: sharing (2 of 14)

[All parts](../sharing.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `sharing.secret` | **secret**, ≥ 32 bytes, **never the same as `threadTools.secret`**; required unless `mode` is `disabled`. A link is `base64url(nonce ‖ HMAC-SHA256(secret, "share/v1" ‖ thread_id ‖ nonce)[0..16])`: a copy of the database alone cannot make one, and the owner can always copy their link again (the server recomputes it from the thread's row under the current secret). Losing it ends every link until the owners copy them again | — | now |
| `sharing.previousSecret` | **secret**, ≥ 32 bytes, not the current one, not `threadTools`'s; needs `secret`. For verifying only (a rotation): links made under either still open, and a re-copied link carries the new MAC. Drop it after the owners have had time to copy, or accept that every link made under the old secret then 404s (the nonce is intact; the owner's next copy works) | — | now |
| `sharing.public.stepIo` | boolean, `false`; a public reader sees steps' labels and states, not their input, output and detail. **Only with `mode: public`** (a key that does nothing is an error) | — | now |
| `sharing.public.files` | boolean, `false`; a public reader cannot open the thread's files. Only with `mode: public` | — | now |
