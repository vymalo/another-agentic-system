# The sign-up hook request

Part of [the sign-up hook](../signup-hook.md).

`POST` to the URL, `Content-Type: application/json`, with these headers:

| Header | Value |
|---|---|
| `Signup-Hook-Timestamp` | Whole seconds since the Unix epoch |
| `Signup-Hook-Nonce` | 32 lowercase hex characters, from 16 random bytes |
| `Signup-Hook-Signature` | `v1=` and the lowercase hex HMAC-SHA256 of the signed text, keyed with the secret |

The signed text is `v1`, a newline, the timestamp, a newline, the nonce, a newline and the body bytes exactly as sent.

The body is all the hook is told. With `mode: invite_only`:

```json
{"version":1,"event":"signup","email":"ada@example.com","subject":"3b1d7e52"}
```

`subject` is the identity provider's `sub`, left out when the credential has none. No token, name, role or thread is sent.

With `mode: verify` the body is version 2:

```json
{"version":2,"event":"first_run","person":"3b1d7e52","subject":"3b1d7e52","email":"ada@example.com"}
```

`person` is the key the orchestrator knows the person by, lower-cased, and is always there. `subject` and `email` are left out when they are not known, so don't rely on the address. The signature scheme is the same `v1`.

## What your hook must do

1. Recompute the signature over the raw body and compare in constant time. Refuse a mismatch.
2. Refuse a timestamp more than 300 seconds from your clock.
3. Refuse a nonce seen inside that window; keep nonces 300 seconds.
4. Answer within the timeout.

The orchestrator keeps no replay state: the nonce and timestamp are yours to check.
