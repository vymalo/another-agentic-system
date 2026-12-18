# Identity: the checks of a renewal

Part of [the identity extension (v1)](../person-v1.md), [the lease](the-lease.md).

The orchestrator checks in order:

1. The rate limit and the lease key, as for a lease.
2. The handle: its form, signature, `iss` and times. Renewal is on. Its `thr` is the path's `{threadId}`, and `ori` is no more than `links.github.leaseRenewMaxSecs` ago.
3. Every check of a lease that needs no assertion, made again from the store. That is the agent, the owner's pseudonym, the current job, the unfinished thread and a usable `linked` link.

Steps 2 and 3 give one answer, `403 lease_refused`, for every handle not accepted. An agent refused with `403` falls back to a lease with an assertion, if it still holds a valid one. `409 job_over`, `404 not_linked`, `409 needs_relink` and `503` are as for a lease.

The handle rotates: each answer carries a new one with the same `ori`. The orchestrator keeps no record of a handle, so an older one is good until its own `exp`, at most one lease.

A chain of renewals ends at the earliest of three events. They are `links.github.leaseRenewMaxSecs` after the first lease (default 4 hours), the end of the job, and the person unlinking.
