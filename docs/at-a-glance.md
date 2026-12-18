# At a glance

<DsPicture name="strip" alt="another-agentic-system by the numbers: 2 client apps, 4 surface crates, 1 Helm chart, 2 licences to pick from." />

The numbers are read from the repository and can drift. Count again:

- **0 agents hosted:** it drives any A2A agent.
- **57 orchestrator crates:** `ls -d orchestrator/crates/*/ | wc -l`. The binary is in `orchestrator/bin/`.
- **Postgres:** the job ledger and event log are the only durable state.
- **3 protocols:** A2A, MCP and AG-UI ([Concepts](concepts.md)).
- **2 client apps:** `web/` and `apps/tauri/`.
- **4 surface crates:** `ls orchestrator/crates | grep -c '^surface-'`.
- **1 Helm chart:** `deploy/chart`.
- **2 licences:** Apache-2.0 or MIT.
