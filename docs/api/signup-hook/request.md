# The sign-up hook request

Part of [the sign-up hook](../signup-hook.md).

`POST` to the URL, `Content-Type: application/json`, with these headers:

| Header | Value |
|---|---|
| `Signup-Hook-Timestamp` | Whole seconds since the Unix epoch |
| `Signup-Hook-Nonce` | 32 lowercase hex characters, from 16 random bytes |
| `Signup-Hook-Signature` | `v1=` and the lowercase hex HMAC-SHA256 of the signed text, keyed with the secret |

The signed text is `v1`, a newline, the timestamp, a newline, the nonce, a newline and the body bytes exactly as sent.

The body is all the hook is told:

```json
{"version":1,"event":"signup","email":"ada@example.com","subject":"3b1d7e52"}
```

`subject` is the identity provider's `sub`, left out when the credential has none. No token, name, role or thread is sent.

## What your hook must do

1. Recompute the signature over the raw body and compare in constant time. Refuse a mismatch.
2. Refuse a timestamp more than 300 seconds from your clock.
3. Refuse a nonce seen inside that window; keep nonces 300 seconds.
4. Answer within the timeout.

The orchestrator keeps no replay state: the nonce and timestamp are yours to check.
