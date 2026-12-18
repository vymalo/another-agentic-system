# Projects: constants and units

Part of [Projects (v1)](../projects-v1.md).

All proposed except `STALE_DAYS`, the owner's (row 20).

| Name | Value | Limits |
|---|---|---|
| `MAX_PROJECTS` | 50 | projects one person owns |
| `MAX_NAME`, `MAX_DESCRIPTION` | 80, 500 | scalar values |
| `MAX_REPOSITORIES`, `MAX_REPO_NAME` | 16, 32 | repositories; a repository `name` |
| `MAX_URL`, `MAX_PATH`, `MAX_BRANCH` | 2048, 4096, 255 | bytes of a repository `url`, `path`, `defaultBranch` |
| `MAX_INSTRUCTIONS_BYTES` | 16384 | UTF-8 bytes |
| `MAX_MEMBERS`, `MAX_EMAIL` | 100, 254 | members (owner not counted); email bytes |
| `MAX_MODEL_SERVERS` | 8 | model servers |
| `MAX_ID` | 64 | bytes of `workspaceId`, `defaultAgent`, a model server id |
| `STALE_DAYS`; `MIN_`, `MAX_STALE_DAYS` | 7; 1, 365 | default and bounds of `cleanup.staleDays` |
| `MAX_REQUEST_BYTES`, `PAGE` | 65536, 100 | request body; projects per list answer |

**Units.** A length counts Unicode scalar values, except a URL, path, branch, email and id (bytes) and `instructions` (UTF-8 bytes). A JSON string with a lone surrogate is not text: 400 `bad_request`. The server never trims: white space at either end of a name is an error. Error offsets, where they exist, count UTF-16 code units ([`prompts-v1.md`](../prompts-v1/text-rules.md#units)).
