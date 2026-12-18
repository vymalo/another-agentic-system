# Thread tools: verifying the token

Part of [the token](token.md).

All of these, in order. Any failure is the same answer: `401`, `WWW-Authenticate: Bearer error="invalid_token"`, no detail, nothing written or called.

1. At most 2 KiB, three segments.
2. The header is exactly HS256 and JWT, and `kid` names the current or previous key.
3. The signature matches, in constant time.
4. Every claim is present and well formed; `caller` is `main` or `ask:<n>`; a `main` has depth 0.
5. `iss` and `aud` are the expected ones.
6. `exp` is later than now minus 30 seconds, and `iat` not later than now plus 30 seconds.
7. `sub` equals the path's thread id.
8. The thread exists and the caller is its agent.
   - For `main`, the thread's agent is `agt`.
   - For `ask:<n>`, the token's `job` is the thread's current job. Ask n of it must be on the ledger as agent `agt` at the token's `depth`.
   - An ask that has ended is still on the ledger. Its token opens the endpoint (a dead token would be a worse answer mid-call) and its calls are told "this task is over".
   - An ask of an earlier job is not on the ledger: the same `401`.

A store failure is not a failed token. It is `503` with `Retry-After`, so the agent does not take a transient fault for a dead token. A request with no `Authorization` header (or two, or another scheme) gets `401` with `WWW-Authenticate: Bearer` and no error code (RFC 6750). The Host is checked against `THREAD_TOOLS_ALLOWED_HOSTS` after the token (403), so a stranger learns nothing of the hosts.

More: [reading rules](token-reading-rules.md).
