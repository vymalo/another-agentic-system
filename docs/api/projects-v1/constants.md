# Projects (v1): constants and units

Part of [Projects (v1)](../projects-v1.md). Every value is proposed, except `STALE_DAYS`, which is the owner's (row 20).

| Name | Value | Meaning |
|---|---|---|
| `MAX_PROJECTS` | 50 | Most projects one person owns |
| `MAX_NAME` | 80 | Longest `name` |
| `MAX_DESCRIPTION` | 500 | Longest `description` |
| `MAX_REPOSITORIES` | 16 | Most repositories of a project |
| `MAX_REPO_NAME` | 32 | Longest repository `name` |
| `MAX_URL`, `MAX_PATH`, `MAX_BRANCH` | 2048, 4096, 255 | Longest repository `url`, `path`, `defaultBranch`, in bytes |
| `MAX_INSTRUCTIONS_BYTES` | 16384 | Longest `instructions`, in UTF-8 bytes |
| `MAX_MEMBERS` | 100 | Most members of a cloud project, the owner not counted |
| `MAX_EMAIL` | 254 | Longest member `email`, in bytes |
| `MAX_MODEL_SERVERS` | 8 | Most model servers |
| `MAX_ID` | 64 | Longest `workspaceId`, `defaultAgent` or model server id, in bytes |
| `STALE_DAYS` | 7 | Default `cleanup.staleDays`: idle days before a worktree is stale |
| `MIN_STALE_DAYS`, `MAX_STALE_DAYS` | 1, 365 | Bounds of `cleanup.staleDays` |
| `MAX_REQUEST_BYTES` | 65536 | Largest request body |
| `PAGE` | 100 | Most projects in one `listProjects` answer |

## Units

A length is in Unicode scalar values, except a URL, path, branch, email and id (bytes) and `instructions` (UTF-8 bytes). An error offset is in UTF-16 code units, as in [`prompts-v1.md`](../prompts-v1/units.md). A JSON string with a lone surrogate is not text: `400 bad_request`. The server **never trims**: white space at either end of a name is an error.
