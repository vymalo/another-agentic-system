# A2A extension: identity (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/identity/v1`
- **Status:** ⚠️ partial · accepted 2026-11-24 ([ADR 0064](../architecture/09-architecture-decisions.md)). Built on the orchestrator's side: the assertion, the keys, the send and the account store with the GitHub adapter ([`links`](config/people/links.md)). The same holds for [the lease of the person's GitHub token](person-v1/the-lease.md). The coder's side (ADR 0072) redeems the lease; `cargo xtask dev e2e person` runs both against a mock GitHub. *Unverified*: GitHub.com. **Not built:** the coder's [renewal](person-v1/lease-answer.md).
- **Defined by:** the orchestrator. **Used by:** agents that must know who the person is, the coder first.
- **Not the `person` member of [`thread-tools/v1`](thread-tools-v1/person-member.md)**, which is what the person said. This is who the person is.

An agent acting for a person must know who they are without their e-mail. Each message carries a short-lived signed assertion with a pseudonym stable for one person and one agent. It is a statement, not a permission.

More: [who does what](person-v1/roles.md), [the card and the message](person-v1/card.md), [the assertion](person-v1/assertion.md), [the pseudonym](person-v1/pseudonym.md), [keys](person-v1/keys.md), [refusals](person-v1/refusals.md), [vectors](person-v1/vectors.md), [the lease](person-v1/the-lease.md). Configuration: [`person`](config/people/person.md).
