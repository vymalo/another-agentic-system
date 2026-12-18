# Projects: settings and read-only members

Part of [the fields](fields.md).

| Member | Rule | Error |
|---|---|---|
| `members` | `[]` for a local project; 0 to `MAX_MEMBERS` of `{email, role}` for a cloud one ([members](members.md)) | 400 `bad_members`; 422 `local_project_members` |
| `tier` | `{default?, ceiling?}`, each `plan`, `edits`, `auto` or `bypass`; `default` not above `ceiling` ([tier](tier-and-servers.md)) | 400 `bad_tier` |
| `defaultAgent` | An agent id of 1 to `MAX_ID` bytes the caller may invoke; absent is none | 400; 422 `unknown_agent` |
| `modelServers` | 0 to `MAX_MODEL_SERVERS` distinct ids of the caller's servers, in order | 400 `bad_model_servers`; 422 `unknown_model_server` |
| `cleanup` | `{staleDays, mode}`; absent is `{7, "ask"}` ([clean-up](cleanup-and-home.md)) | 400 `bad_cleanup` |
| `state`, `owner`, `own` | Read only: `active` or `archived`; the maker's lower-cased email; `true` for the owner | |
| `revision`, `createdAt`, `updatedAt` | As a prompt's ([`prompts-v1.md`](../prompts-v1/routes.md)). `revision` is a decimal string that grows with every write across all projects and is never given twice | |
