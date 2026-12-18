# Projects: the fields

Part of [Projects (v1)](../projects-v1.md). Vectors: [`projects.json`](../examples/projects/projects.json).

| Member | Rule | Error |
|---|---|---|
| `id` | Server-made: `pr-` and 12 of `[a-z0-9]`; global | 400 `bad_request` |
| `name` | 1 to `MAX_NAME`; no control character (U+0000-U+001F, U+007F-U+009F), bidirectional control or separator ([as a prompt's title](../prompts-v1/text-rules.md#text-a-person-reads)); no U+0020, U+0009, U+000A or U+000D at either end; unique per owner and workspace | 400 `bad_name`; 409 `name_taken` |
| `description` | 0 to `MAX_DESCRIPTION`; no control character but U+0009 and U+000A; no bidirectional control or separator | 400 `bad_description` |
| `workspaceId` | `^[A-Za-z0-9_.:-]{1,64}$`; fixed; the caller belongs to it | 400; 404; 422 `fixed_member` on write |
| `home` | `cloud` or `local`; fixed ([home](cleanup-and-home.md)) | 400; 422 `fixed_member` on write |
| `repositories` | 0 to `MAX_REPOSITORIES` ([a repository](repository.md)) | 400 `bad_repository` |
| `instructions` | 0 to `MAX_INSTRUCTIONS_BYTES`; no control character but U+0009, U+000A, U+000D | 400 `bad_instructions` |

Absent `description` and `instructions` are empty. More members: [settings](fields-settings.md).

Rules are tried in this order and the first failure is the error. Shape (400 `bad_request`), `name`, `description`, `repositories` (each in order, members in the order of [its table](repository.md)), `instructions`, `members`, `tier`, `defaultAgent` (422), `modelServers`, `cleanup`.
