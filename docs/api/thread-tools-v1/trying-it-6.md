# A2A extension: thread tools (v1): Trying it, part 6

Part 6 of [A2A extension: thread tools (v1): Trying it](trying-it.md).

1. The token is at most 2 KiB and has three segments.
2. The header is exactly HS256 and JWT, and `kid` names the current or the previous key.
3. The signature matches, compared in constant time.
4. The claims parse: every one present and well formed, `caller` is `main` or `ask:<n>`, a `main` has depth 0.
5. `iss` and `aud` are the expected ones.
6. `exp` is later than now minus 30 seconds, and `iat` is not later than now plus 30 seconds.
7. `sub` equals the thread id in the path.
8. The thread exists, and the caller is its agent: for `main`, the thread's agent is `agt`. For `ask:<n>` (slice 10),
   the token's `job` is the thread's current job and ask n of it is on the thread's ledger **as the agent `agt`, at the
   token's `depth`**. *Built*, both. An ask that has **ended** is still on the ledger: its token opens the endpoint (a
   dead token would be a worse answer to an agent in the middle of a call) and its calls are told "this task is over".
   An ask of an earlier job is not on the ledger, which the next job reset: that is the same `401`.

Next: [part 7](trying-it-7.md).
