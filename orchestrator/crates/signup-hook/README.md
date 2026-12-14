# orch-signup-hook

The operator's sign-up verification hook (issue #295, [the sign-up gate](../../../docs/api/signup.md)). When the gate admits a new person,
the application calls this crate once. It sends one HTTPS `POST` to the URL the operator configured, signed with HMAC-SHA256, and reads
`allow` or `deny`. Off unless `signup.hook` is written.

**Fail closed.** Only a 200 whose body says `allow` admits anyone. A timeout, a refused connection, a redirect, any other status and an
answer that is too long or has the wrong shape is a `HookError`. The caller refuses the sign-up with 503.

| Item | What |
|---|---|
| `SignupHook` | The object-safe trait the application holds: `check(&Person) -> Result<Verdict, HookError>`. |
| `HttpHook::new(HookSettings)` | The adapter, behind the feature `http` (the binary turns it on; the application holds the trait only, so `orch-embed` has no HTTP client). No redirect, no proxy from the environment, `https` only, no kept connection, a timeout over the whole exchange. |
| `HookSettings::new(url, secret, timeout_ms)` | Refuses a URL that is not `https` with a host, or has credentials or a fragment, and a timeout outside 100 to 10000 ms. `Debug` shows neither the URL nor the secret. |
| `Person { email, subject }` | All the hook is told. `Debug` shows neither field. |
| `sign(secret, timestamp, nonce, body)` | `v1=` and the lowercase hexadecimal HMAC-SHA256 of `v1\n<timestamp>\n<nonce>\n` and the body. |
| `parse_answer(bytes)` | The strict reader of the answer: `{"decision":"allow"}` or `{"decision":"deny","reason":"<code>"}`. |
| `HookError` | `Timeout`, `Unreachable`, `Status`, `BadAnswer`. `kind()` is a word for the log. |

The headers are `Signup-Hook-Timestamp`, `Signup-Hook-Nonce` and `Signup-Hook-Signature`. The hook checks the timestamp (within 300 seconds)
and refuses a nonce it has seen; the orchestrator keeps no state for that.

```sh
cargo test -p orch-signup-hook
```
