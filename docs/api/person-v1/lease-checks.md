# Identity: the checks of a lease

Part of [the identity extension (v1)](../person-v1.md), [the lease](the-lease.md).

The orchestrator checks in this order. It reads nothing of the person until the previous check passes.

1. The bearer key is one of the lease keys. Every key is compared in constant time. No key, or an unknown one, is `401` with `WWW-Authenticate: Bearer error="invalid_token"`.
2. The assertion is one this orchestrator signed, for its own issuer, inside its times (30 seconds of skew, as for every assertion). Its `thr` is the `{threadId}` of the path. The orchestrator does not check `aud`, because step 4 binds the assertion to the agent more strongly.
3. The thread exists. The key's agent is the thread's agent (`caller: main`), or an agent of the job's asks at that depth (`caller: ask:<n>`).
4. `sub` is the pseudonym the orchestrator derives for that agent and the thread's owner. The owner comes from the thread, never from the request. An assertion minted for another agent or person fails here.
5. `job` is the thread's current job, and the thread is not finished.
6. The person has a `linked` link whose token can be used. The orchestrator refreshes the token first if it would end within the lease.

Steps 2, 3 and 4 give one answer, `lease_refused`, so a caller learns nothing about whose thread it asked for.
