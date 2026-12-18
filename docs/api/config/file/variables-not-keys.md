# Variables that are not keys

| Variable | Why it has no key |
|---|---|
| `ORCH_CONFIG_FILE` | Names the file (also `--config`). Kept for good. Unset: the environment alone configures the process |
| `RUST_LOG` | The `tracing-subscriber` `EnvFilter`, read first. Unset: `info,rmcp=off`. **`rmcp=off` is added to a value that does not name `rmcp`** (`RUST_LOG=info` runs as `info,rmcp=off`): `rmcp`, the MCP library, logs what servers say and the URL of a failed request ([`orch-log-filter`](../../../../orchestrator/crates/log-filter/README.md)). Kept for good |
| `HOSTNAME` | Set by the container runtime; only the first part of `server.instanceId`'s default |
| `tokenEnv` names of the agents file and the MCP tokens file (`CODER_A2A_TOKEN`, `MCP_TOKEN_<NAME>`) | Those files name them and hold references, not values |

`ORCH_ROLE` and `ORCH_INSTANCE_ID` (flags `--role`, `--instance-id`) stay as **process overrides**: they describe one process, not the deployment. They win over the file and log at `info`. *Inventory (2026-10-02):* the code declares 52 variables as flags with an environment fallback (`HOSTNAME` hidden) plus `RUST_LOG`: 53 names, 51 mapped to a key above.
