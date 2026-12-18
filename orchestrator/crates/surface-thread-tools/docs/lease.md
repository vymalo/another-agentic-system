# The lease of a GitHub token (ADR 0064)

`ThreadToolsConfig::with_github_lease(GithubLease)` mounts `POST /thread-tools/{threadId}/person/lease` on the machine router.

1. A coder sends its lease key (`person.agents.<id>.leaseKey`, a bearer) and the person's assertion for the job. The key names the agent, compared in constant time.
2. The route checks the assertion: this orchestrator's own, inside its times, `thr` equal to the path.
3. The application checks the thread, agent, the pseudonym `sub` for the thread's owner, the job and the link (`App::lease_github_token`, called `Box::pin`ned).
4. It answers `{token, tokenType, expiresAt}` with `Cache-Control: no-store`, or one of the refusals of [the lease page](../../../../docs/api/person-v1/the-lease.md).

The token, key and assertion are in no log. Tests: `tests/lease.rs` runs every case over a real port; `tests/lease_logs.rs` looks for the token in every log line.
