# The verifier: abandoned or unavailable

- **Abandoned.** Anything that ends a verification before its verdict (another source failed the round, the user wrote, the thread was cancelled) ends the subagent with `result: {status: "canceled"}`. It ends in the same response as the event that ended it. When CI is also required, a hold (timeout, failure) ends it this way too. The closing interrupt says why, because the log cannot tell which source the hold was about.
- **Unavailable.** With no CI required, a thread held while the verifier is out was held for it. The verifier failed, refused, asked for input nobody can give, or was too slow. The subagent ends with `SUBAGENT_ERROR` (`code: "verifier_failed"`, the hold's message), before the interrupt that asks the user.

Example run input, three attempts lowered to two:

```json
{"threadId": "…", "runId": "…", "messages": [{"id": "…", "role": "user", "content": "fix the login"}],
 "forwardedProps": {"vymalo.gate": {"require": ["agent-checks"], "maxAttempts": 2}}}
```
