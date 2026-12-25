# Teams, sign-up, blocks

**`TeamBindingStore` (ADR 0074).** One A2A binding per `(thread, member)` of a team thread: the agent, the context the agent assigned (adopted once, ADR 0055), the task and its state. Two members never share a context (`Refused("context_taken")`); a member keeps its agent until unbound (`Refused("member_agent_changed")`). Not a supertrait of `ThreadStore`. `MemoryStore`, `PgStore`, `SqliteStore` implement it; testkit `team_binding_store_conformance!`.

**`SignupInvites`.** The invitations of the sign-up gate. A row holds the SHA-256 digest of a token, the address, issuer and expiry, and when and by whom it was redeemed or revoked. `redeem` is one atomic step that admits only the person whose key is the invitation's address, once. `revoke` ends the admission and keeps the row. `MemorySignupInvites`, `signup_conformance!`; `PgSignupInvites` implements it. The embedded SQLite store has no sign-up gate.

**`SignupProofs`.** The people the operator's hook allowed a first run (`signup.mode: verify`). Only an allow is kept; `record` is idempotent. `MemorySignupProofs`, `signup_proofs_conformance!`; `PgSignupProofs` implements it.

**`ProjectStore`.** The shared projects (ADR 0139). `change` runs one closure on a whole project alone, so every rule is `orch_core::Project`'s and no caller retries. `MemoryProjectStore`, `project_store_conformance!`; `PgProjects` implements it.

**`PersonBlocks`.** The kill-switch blocks. A row has the person stopped, who blocked them, when and why, and once lifted, who lifted it, when and why. A person has at most one standing block; `block` is one atomic step; `lift` keeps the row. See [pause](../schedules-pause.md). `MemoryPersonBlocks`, `blocks_conformance!`; `PgPersonBlocks` and `SqliteStore` implement it.
