# The sign-up verification hook

An operator can run one HTTPS endpoint that decides whether a new person may be admitted. Off by default: without `signup.hook` nothing is called and nothing changes.

It is for one job. An invitation list cannot tell that two e-mail addresses belong to one person. Your own systems can. The hook lets you check, and the orchestrator obeys the answer.

## Turn it on

```yaml
signup:
  hook:
    url: https://verify.example.com/signup
    secret: { env: SIGNUP_HOOK_SECRET }   # at least 32 bytes
    timeoutMs: 3000                       # 100 to 10000
```

| Key | Meaning | Default |
|---|---|---|
| `signup.hook.url` | The one URL that is called. `https`, a host, no user name or password, no fragment | required |
| `signup.hook.secret` | A reference to the signing secret, at least 32 bytes. Never the value | required |
| `signup.hook.timeoutMs` | How long the whole call may take, connect to last byte | `3000` |

The orchestrator refuses the file (exit 78) for a URL that is not `https` or a timeout out of range. It also refuses a secret that is missing, short or equal to another purpose's secret. The hook needs the `signup` section, so people must be named by e-mail.

## When it is called

When a person redeems an invitation, after the token and the address check out and before the invitation is spent. An operator who passes the gate through `admin` is never asked. A person who is already admitted is not asked again.

- **Allow.** The invitation is spent and the person is admitted.
- **Deny.** The person gets 403 `signup_denied` and a fixed sentence. The invitation stays open.
- **No answer.** The person gets 503 `signup_hook_unavailable` with `Retry-After: 5`. The invitation stays open. The gate fails closed.

The reason code of a deny goes to the orchestrator's log and never to the person.

## The request

`POST` to the URL, `Content-Type: application/json`, with these headers.

| Header | Value |
|---|---|
| `Signup-Hook-Timestamp` | The time of the request, in whole seconds since the Unix epoch |
| `Signup-Hook-Nonce` | 32 lowercase hexadecimal characters, from 16 random bytes |
| `Signup-Hook-Signature` | `v1=` and the lowercase hexadecimal HMAC-SHA256 of the signed text, keyed with the secret |

The signed text is `v1`, a newline, the timestamp, a newline, the nonce, a newline and the body bytes exactly as sent.

The body holds all the hook is told:

```json
{"version":1,"event":"signup","email":"ada@example.com","subject":"3b1d7e52"}
```

`subject` is the identity provider's `sub` and is left out when the credential has none. The request carries no token, no name, no role and no thread.

## What your hook must do

1. Recompute the signature over the raw body and compare it in constant time. Refuse a mismatch.
2. Refuse a timestamp more than 300 seconds from your clock.
3. Refuse a nonce you saw inside that window. Keep nonces for 300 seconds.
4. Answer within the timeout.

The orchestrator keeps no replay state. The nonce and the timestamp are yours to check.

## The answer

Only HTTP 200 counts. The body is one of these, at most 4096 bytes.

```json
{"decision":"allow"}
{"decision":"deny","reason":"duplicate_identity"}
```

`reason` is optional: 1 to 64 characters of `a-z`, `0-9`, `_`, `-` and `.`. An unknown member, an unknown decision or a bad reason is a failure, not a deny. So is any other status, including a redirect and a 403.

## What the client will not do

- It calls the configured URL and no other. It follows no redirect.
- It speaks `https` only and reads no proxy from the environment.
- It keeps no connection and reads at most 4096 bytes of the answer.
- It never logs the address, the URL or the secret.

## Rotate the secret

Change the secret on your hook to accept both, change the orchestrator's, restart it, then drop the old one. A request signed with the wrong secret fails the signature and is a 503 for the person until both sides agree.

## Problems

| Status | Code | When |
|---|---|---|
| 403 | `signup_denied` | The hook said `deny`. |
| 503 | `signup_hook_unavailable` | The hook timed out, could not be reached, answered with another status or gave an answer that is not valid. `Retry-After: 5`. |

See also [the gate](signup.md).
