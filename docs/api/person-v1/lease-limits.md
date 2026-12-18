# Identity: lease limits and configuration

Part of [the identity extension (v1)](../person-v1.md), [the lease](the-lease.md).

- A lease with an assertion needs one that is still valid (`person.assertionTtlSecs`, default 300, at most 3600). A job that outlives it renews, up to `links.github.leaseRenewMaxSecs`. A coder that lets a lease end after its assertion ended cannot lease again.
- The orchestrator keeps no record of a lease, so it cannot list or revoke one. An unlink ends the link at once and the next lease is `not_linked`. A token already handed out lives until `expiresAt`, and GitHub ends it with the grant.
- Asked agents (`ask:<n>`) may lease. A team member that runs another agent than the thread's may not.

**Configuration.**

[`person.agents.<id>.leaseKey`](../config/people/person.md) and `links.github.leaseTtlSecs`, `leaseRenewMaxSecs`, `leaseRatePerMinute` and `leaseRateLimit` ([links](../config/people/links.md)). A lease key needs `links.github`.
