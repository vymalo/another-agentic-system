---
sidebarTitle: "5 · Crates: adapters"
---

# Orchestrator crates: adapters and tooling

The crates that implement the ports, and the ones that only help build or test. Rows were verified 2026-12-09 at commit 303d1e7e; a row's port is the trait found in its `impl` blocks. Core, ports, app and surfaces: [the previous page](05-orchestrator-crates.md).

![Four families of adapters, stores, agents and tools, artifacts and secrets, push and platform, each implementing traits of orch-ports.](05-orchestrator-adapters/families.svg)

- [Stores](05-orchestrator-adapters/stores.md)
- [Agents, model and tools](05-orchestrator-adapters/agents.md)
- [Artifacts, secrets and credentials](05-orchestrator-adapters/secrets.md)
- [Push and platform](05-orchestrator-adapters/platform.md)
- [Tooling](05-orchestrator-adapters/tooling.md): the server binary depends on none of it.
