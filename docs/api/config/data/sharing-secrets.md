# Every key: sharing secrets and public options

| Key | Type, default |
|---|---|
| `sharing.previousSecret` | **secret**, ≥ 32 bytes, not the current one nor `threadTools`'s; needs `secret`. Verifying only (a rotation): links under either still open and a re-copied link carries the new MAC. Drop it after owners had time to copy, or every link made under the old secret 404s (the nonce is intact; the owner's next copy works) |
| `sharing.public.stepIo` | boolean, `false`: a public reader sees steps' labels and states, not input, output and detail. **Only with `mode: public`** (a key that does nothing is an error) |
| `sharing.public.files` | boolean, `false`: a public reader cannot open the thread's files. Only with `mode: public` |
