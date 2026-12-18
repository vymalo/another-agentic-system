# Conventions

Part of [Contributing](../CONTRIBUTING.md).

- **Conventional Commits**, enforced by `cargo xtask check commit-lint` in the local hook and CI, on the pull request title and every commit: `<type>[(scope)][!]: <description>`; types `feat fix docs style refactor perf test build ci chore revert`.
- **Decisions are ADRs.** Ask the owner to add the next number to their private context repository, and add a row to [`09-architecture-decisions.md`](../docs/architecture/09-architecture-decisions.md). Change a past decision with a dated status note or a new ADR, never by rewriting. The `write-adr` skill in `.agents/skills/` has the format.
- **Mark facts** about third parties and what runs as *verified* (date, source) or *unverified*; say what is proven on mocks.
- **Docs.** Every change updates its docs in the same pull request: [Writing docs](../docs/writing-docs.md) has the rules and the gate.
- **Crate READMEs.** Every crate under `orchestrator/crates/` and `orchestrator/bin/` has a `README.md`. Update it with any change to the crate's public API, environment variables or tests; `tools/docs-check` fails on a missing one.
- **Rust.** `thiserror` in libraries, `anyhow` in binaries. No `f64` for time or money; `jiff` for time. `tokio-postgres` and `axum`; pools and connections through `orch-pg-connect`, migrations through `orch-pg-migrate`. **No `sqlx`** (`cargo xtask check sqlx-out`). The `core` crate has no async or I/O. Never edit an applied migration: CI refuses it.
- **Secrets** are references in the configuration (ADR 0034), never in a file, log or issue.
