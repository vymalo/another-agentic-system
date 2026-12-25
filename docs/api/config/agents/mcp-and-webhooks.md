# Every key: mcp and webhooks

| Key | Type, default | Replaces |
|---|---|---|
| `mcp.tokensFile` | path; none: only people's own [API keys](../../api-keys.md) get in at `/mcp`. Entries are `{user, tokenEnv, role?}` ([the users](mcp-tokens.md)); `role` is one of `auth.roles` (the built-in `user` and `admin` without them); without one the token has the default role | `MCP_TOKENS_FILE` |
| `mcp.allowedHosts` | list of `host[:port]`; required when `mcp` is mounted | `MCP_ALLOWED_HOSTS` |
| `mcp.allowedOrigins` | list of origins, `[]` | `MCP_ALLOWED_ORIGINS` |
| `mcp.waitMaxSecs` | 1 to 86400, `3600` | `MCP_WAIT_MAX_SECS` |
| `mcp.waitMaxConcurrent` | ≥ 1, `256` | `MCP_WAIT_MAX_CONCURRENT` |
| `mcp.waitMaxPerUser` | ≥ 1, `16` | `MCP_WAIT_MAX_PER_USER` |
| `webhooks.generic.secrets` | 1 or 2 **secrets**, each ≥ 32 bytes; required when `webhook-generic` is mounted | `WEBHOOK_GENERIC_SECRETS` (one variable, comma rule kept) |
| `webhooks.generic.maxSkewSecs` | ≥ 1, `300` | `WEBHOOK_GENERIC_MAX_SKEW_SECS` |
| `webhooks.github.secrets` | 1 or 2 **secrets**; required when `webhook-github` is mounted | `WEBHOOK_GITHUB_SECRETS` (comma rule kept) |
| `webhooks.github.maxAgeSecs` | ≥ 1, `86400` | `WEBHOOK_GITHUB_MAX_AGE_SECS` |
| `webhooks.githubApps` | `{openbao, …}` ([ADR 0136](../../../architecture/09-architecture-decisions.md), [the route](../../webhooks/github-apps.md)); required when `webhook-github-apps` is mounted, and it needs `provisioner` | none |
| `webhooks.githubApps.openbao` | `{address, authRole, mount, kubernetesMount, caFile?, serviceAccountTokenFile?}`: where the App's webhook secret is **read**. `address`: an `http` or `https` URL; `authRole`: the Kubernetes auth role, which carries a read-only policy; `mount` `secret`, `kubernetesMount` `kubernetes`; `caFile`: PEM certificates, read at start; `serviceAccountTokenFile`: the pod's own | none |
| `webhooks.githubApps.secretsPath` | path, `github-apps`; a secret path the registry names that is not `<it>/<app>/webhook` is refused | none |
| `webhooks.githubApps.bodyLimitBytes` | 1024 to 26214400, `5242880` | none |
| `webhooks.githubApps.readTimeoutSecs` | 1 to 60, `10` | none |
| `webhooks.githubApps.maxAgeSecs` | 60 to 2592000, `259200`; older events are dropped | none |
| `webhooks.githubApps.triggers` | list of `OWNER`, `MEMBER`, `COLLABORATOR`, `CONTRIBUTOR`; `[OWNER, MEMBER, COLLABORATOR]`; who may start work | none |
| `webhooks.githubApps.label` | lower-case letters, digits and `-`, `kombi`; the label that starts a run, and `<label>:<name>` that picks a Kombi | none |
| `webhooks.githubApps.mention` | bool, `true`; whether a mention of the bot starts a run | none |
| `webhooks.githubApps.defaultAgent` | agent id, `coder`; where an event of a person's App goes when no label names a Kombi | none |
| `webhooks.githubApps.limits` | `{startsPerHour 10, startsPerSenderPerHour 3, deliveriesPerHour 600}`, each ≥ 1; the per-sender limit is at most the other | none |
| `memory` | `{}` ([ADR 0091](../../../architecture/09-architecture-decisions.md), [memory](../../memory-v1.md)). **Off by default**: absent, no note is kept and its procedures answer 404 `memory_disabled`. Written: a person keeps their own notes; an agent has no grant until given | none |
