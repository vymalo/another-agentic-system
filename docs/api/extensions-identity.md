# A2A extensions: identity and schedules

Part of [the extension index](extensions.md#the-table).

| Extension | URI suffix | Status | What it is for | Contract |
|---|---|---|---|---|
| **Identity** | `identity/v1` | ⚠️ partial · the orchestrator's side is built: the assertion, keys at `GET /identity/v1/jwks.json`, the `person` configuration, the send, the GitHub link and the lease route. The coder verifies the assertion and redeems the lease in `cargo xtask dev e2e person`, against a mock GitHub. *Unverified*: GitHub.com. Not built: the coder's renewal of a lease | A short-lived signed assertion of who the person is (a pseudonym, never the e-mail) and, when linked, their GitHub account. `POST /thread-tools/{threadId}/person/lease` lets the coder check the person's access before touching a repository. Not the `person` member of `thread-tools/v1`. | [`person-v1.md`](person-v1.md), [ADR 0064](../architecture/09-architecture-decisions.md) |
| **Schedules** | `schedules/v1` | ⚠️ partial · the orchestrator's side is built against the in-process fake agent. *Unverified*: a deployed adam-rs agent with `A2A_SCHEDULES=true`, and `cargo xtask dev e2e agent-schedules` (CI only) | The agent keeps a person's schedule; its firings come back as tasks in the context `schedule/<id>@<due>`. | [`schedules-v1.md`](schedules-v1.md) |
