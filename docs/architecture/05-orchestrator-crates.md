---
sidebarTitle: "5 · Crates: core and edge"
---

# Orchestrator crates: core and edge

Level 3 of the C4 model for the server: the crates of the pure core, the ports, the app and the surfaces. The workspace in `orchestrator/` has 48 library crates and one binary. Each crate has a `README.md`. Rows were verified 2026-12-09 at commit 303d1e7e against each crate's `Cargo.toml`, `lib.rs` and README.

![The binary depends on the surfaces, the app and the adapters. The app depends on the workers, user-tools, schedules and authz crates and on the ports. The ports depend on the core.](05-orchestrator-crates/groups.svg)

An arrow means "depends on". The binary is the only crate that depends on every adapter. Adapters depend on the ports and the core, not on each other, except shared blocks: `orch-pg-connect`, `orch-pg-migrate` and `orch-leaf`.

- [Core and ports](05-orchestrator-crates/core.md)
- [Application](05-orchestrator-crates/app.md)
- [Surfaces, authentication and the binary](05-orchestrator-crates/surfaces.md)
- [AG-UI projection](05-orchestrator-crates/projection.md)
- [Adapters](05-orchestrator-adapters.md)
