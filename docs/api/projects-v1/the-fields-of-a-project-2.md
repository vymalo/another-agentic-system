# Projects (v1): The fields of a project, part 2

Part 2 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

| Member | Rule | Error |
|---|---|---|
| `instructions` | 0 to `MAX_INSTRUCTIONS_BYTES` UTF-8 bytes (absent is empty); no control character except U+0009, U+000A and U+000D (so no U+0000) | 400 `bad_instructions` |
| `members` | `[]` for a local project; 0 to `MAX_MEMBERS` of `{email, role}` for a cloud one ([below](the-fields-of-a-project-6.md#the-members)) | 400 `bad_members`; 422 `local_project_members` |
| `tier` | `{default?, ceiling?}`, each one of `plan`, `edits`, `auto`, `bypass`; `default` not above `ceiling` ([below](the-fields-of-a-project-7.md#the-access-tier)) | 400 `bad_tier` |
| `defaultAgent` | an agent id of 1 to `MAX_ID` bytes the caller may invoke; absent is none | 400 `bad_request`; 422 `unknown_agent` |
| `modelServers` | 0 to `MAX_MODEL_SERVERS` distinct ids of the caller's model servers, in order ([below](the-fields-of-a-project-8.md#the-model-servers)) | 400 `bad_model_servers`; 422 `unknown_model_server` |
| `cleanup` | `{staleDays, mode}` ([below](the-fields-of-a-project-9.md#clean-up)); absent is `{7, "ask"}` | 400 `bad_cleanup` |
| `state` | `active` or `archived`; read only | |
| `owner` | the email of the person who made it (lower-cased); read only | |
| `own` | `true` for the owner; read only | |

Next: [part 3](the-fields-of-a-project-3.md).
