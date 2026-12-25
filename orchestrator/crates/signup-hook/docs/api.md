# API at a glance

| Item | What |
|---|---|
| `SignupHook` | the object-safe trait the application holds: `check(&Person) -> Result<Verdict, HookError>` |
| `FirstRunHook` | the same for `signup.mode: verify`: `check_first_run(&FirstRun)`, body version 2 |
| `HttpHook::new(HookSettings)` | the adapter, behind feature `http` (the binary turns it on; the application holds the trait only, so `orch-embed` has no HTTP client). No redirect, no environment proxy, `https` only, no kept connection, a timeout over the whole exchange |
| `HookSettings::new(url, secret, timeout_ms)` | refuses a URL that is not `https` with a host, or has credentials or a fragment, and a timeout outside 100 to 10000 ms. `Debug` shows neither URL nor secret |
| `Person { email, subject }` | all the hook is told; `Debug` shows neither |
| `FirstRun { person, subject, email }` | all the hook is told before a first run; `Debug` shows none of it |
| `sign(secret, timestamp, nonce, body)` | `v1=` and the lowercase hex HMAC-SHA256 of `v1\n<timestamp>\n<nonce>\n` and the body |
| `parse_answer(bytes)` | strict: `{"decision":"allow"}` or `{"decision":"deny","reason":"<code>"}` |
| `HookError` | `Timeout`, `Unreachable`, `Status`, `BadAnswer`; `kind()` is a log word |

Headers: `Signup-Hook-Timestamp`, `Signup-Hook-Nonce`, `Signup-Hook-Signature`. The hook checks the timestamp (within 300 s) and refuses a nonce it has seen; the orchestrator keeps no state for that. Test: `cargo test -p orch-signup-hook`.
