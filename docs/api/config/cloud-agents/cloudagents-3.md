# The orchestrator's configuration file: cloudAgents (3 of 8)

[All parts](../cloud-agents.md)

| Key | Meaning |
|---|---|
| `models` | The models a person may pick, 1 to 32, in the order the app lists them. Each has an `id` (1 to 64 of `a-z`, `0-9`, `.`, `_`, `-`, unique), a `label` (1 to 80 characters), and the platform's `endpoint` and `model` alias. |
| `toolServers` | The ids of `toolServers` a person may give their agent, at most 64. Each is attached to every new thread of that agent. Absent: none. |
| `skills` | Optional. The sizes of a cloud agent's skills, below. |
| `skills.maxSkillBytes` | The most bytes of one skill, its description, text and files together: 1 KiB to 16 MiB. Absent: 262144 (256 KiB). |
| `skills.maxTotalBytes` | The most bytes of all the skills of one cloud agent: 1 KiB to 64 MiB, not less than `maxSkillBytes`. Absent: 8388608 (8 MiB). |
| `limit` | Optional. The most cloud agents a person may have, by the tier the edge stamps. |
| `limit.tierHeader` | The header of the edge's stamp that carries the tier: lower case, `x-` and then letters, digits and `-`. It may not be a header of the person's identity (`x-edge-sub` and the like). |
| `limit.tiers` | The limit of each tier, at least 1 each. A tier is 1 to 64 of `a-z`, `0-9`, `.`, `_` and `-`. |
