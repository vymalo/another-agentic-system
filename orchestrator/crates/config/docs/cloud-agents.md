# The `cloudAgents` section (ADR 0131)

Off when absent. It needs `provisioner`. [Reference](../../../../docs/api/config/platform/cloud-agents.md).

- **`limit`** (optional) sets a limit by the tier the edge stamps and needs an edge `auth.mode`. With `limit` absent there is no limit.
- **`skills`:** `maxSkillBytes` (256 KiB default) and `maxTotalBytes` (8 MiB), amendment 14.
- **Every form carries `idleTimeout`** (ADR 0132): `^[1-9][0-9]*[smh]$`, from `1m` to `24h`. A missing or out-of-range one is a config error (exit 78) naming `cloudAgents.forms.<kind>.idleTimeout`.

Tests: `tests/cloud_agents.rs` pins the bounds and the absent limit.
