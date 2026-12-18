# Projects (v1): The fields of a project

This page is part of [Projects (v1)](../projects-v1.md).

## The fields of a project

[Vectors: `projects.json`](../examples/projects/projects.json)

| Member | Rule | Error |
|---|---|---|
| `id` | made by the server: `pr-` and 12 characters of `[a-z0-9]`; global; a path id of another form is a 400 `bad_request` | |
| `name` | 1 to `MAX_NAME` scalar values; no control character (U+0000 to U+001F, U+007F to U+009F), no bidirectional control or separator ([as a prompt's title](../prompts-v1.md#text-a-person-reads)); not starting or ending with U+0020, U+0009, U+000A or U+000D; **unique per owner and workspace** | 400 `bad_name`; 409 `name_taken` |
| `description` | 0 to `MAX_DESCRIPTION` scalar values (absent is empty); no control character except U+0009 and U+000A, no bidirectional control or separator | 400 `bad_description` |
| `workspaceId` | `^[A-Za-z0-9_.:-]{1,64}$`; **fixed**; the caller belongs to it, else 404 | 400 `bad_request`; 404; 422 `fixed_member` on a write |
| `home` | `cloud` or `local`; **fixed** (see [the home](the-fields-of-a-project-10.md#the-home)) | 400 `bad_request`; 422 `fixed_member` on a write |
| `repositories` | 0 to `MAX_REPOSITORIES` ([below](the-fields-of-a-project-4.md#a-repository)) | 400 `bad_repository` |

Next: [part 2](the-fields-of-a-project-2.md).
