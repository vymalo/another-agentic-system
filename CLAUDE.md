# Agent guide — another-agentic-system

`AGENTS.md` is a symlink to this file: edit `CLAUDE.md` only. Overview: [architecture](docs/architecture.md). Agent pages: [`.agents/docs/reference/`](.agents/docs/reference/layout.md).

## How we work

AA-SSDLC: load the `aa-ssdlc` skill before any change. Overrides:

- ADRs use `write-adr`'s format and numbering, not `aa-madr`'s; they live in the owner's private repository ([index](docs/architecture/09-architecture-decisions.md)).
- Architecture is arc42: `docs/architecture.md` is the index.
- Open questions are never deleted: they move on the open-questions page of the owner's private repository.
- The *Invariants* win over any skill.

## Invariants

How to check each: [invariants](.agents/docs/invariants.md).

1. **Protocols only** (ADR 0007): no agent host, gateway or host SDK.
2. **Host conveniences are optional extensions** (ADR 0008): detected live, fail closed.
3. **Stateless processes, one event log** (ADR 0001): only Postgres persists.
4. **Verification over consensus** (ADR 0002); **git is the artifact** (0003).
5. **The core is pure** (ADR 0004): no I/O in `transition`; protocols are closed enums.
6. **Swappable implementations** (ADR 0009): a `ports` trait with a testkit per boundary; no runtime plugins.
7. **Naming:** *orchestration layer*; "harness" is the platform's word.
8. **Only `tokio::sync`** (ADR 0115): no `std::sync` lock or channel.

Invariants 5 and 6 are rules 1 to 3 of the `aa-hexagonal` skill; load it for any port.

## Commits

Conventional Commits, enforced by `cargo xtask check commit-lint`: `<type>[(scope)][!]: <description>`. Types: [conventions](contributing/conventions.md).
