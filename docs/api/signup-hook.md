# The sign-up verification hook

One HTTPS endpoint of the operator decides whether a new person may be admitted, or may start a [first run](signup/verify.md). Off by default.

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
| `signup.hook.url` | The one URL called: `https`, a host, no user name or password, no fragment | required |
| `signup.hook.secret` | A reference to the signing secret, at least 32 bytes. Never the value | required |
| `signup.hook.timeoutMs` | The whole call, connect to last byte | `3000` |

The file is refused (exit 78) for a URL that is not `https` or a timeout out of range. It is also refused for a missing or short secret, or one equal to another secret of the file. The hook needs the `signup` section ([the gate](signup.md)).

## When it is called

With `mode: invite_only`: when a person redeems an invitation, after the token and address check out and before the invitation is spent. An `admin` and a person already admitted are never asked.

- **Allow.** The invitation is spent and the person is admitted.
- **Deny.** 403 `signup_denied` and a fixed sentence. The invitation stays open. The reason code goes to the log, never to the person.
- **No answer.** 503 `signup_hook_unavailable` with `Retry-After: 5`, invitation open. The gate fails closed.

With `mode: verify` it is called before a [first run](signup/verify.md) instead, and a deny is 403 `verification_required`.

## Parts

- [The request and what your hook must do](signup-hook/request.md)
- [The answer, the client's limits and rotating the secret](signup-hook/answer.md)
