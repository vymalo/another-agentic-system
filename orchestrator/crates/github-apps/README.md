# orch-github-apps

The adapters behind the App webhook surface ([ADR 0136](../../../docs/architecture/09-architecture-decisions.md), [`orch-surface-webhook`](../surface-webhook/README.md)).

| Port | Adapter | Does |
|---|---|---|
| `GithubAppRegistry` | `PlatformGithubApps` | Finds the App of a `{hook}` in the platform's registry (`GithubAppDirectory`), checks its secret path is `<webhooks.githubApps.secretsPath>/<app>/webhook` (the key path is refused), reads its webhook secrets, and keeps App and secrets for a minute. A hook that is not one is remembered for 30 seconds. |
| `WebhookSecretSource` | `OpenBaoWebhookSecrets` | **Reads** `<kv>/data/<path>` in OpenBao KV v2 over the pod's Kubernetes login. While a rotation lasts it reads the version before the current one too, so both secrets verify. |
| `GithubTargets` | `KombiTargets` | The Kombi an event is for: the App's own, else the one `kombi:<name>` names, else the default agent. |

The reader never writes and never lists. [The OpenBao policy the owner adds](docs/openbao-policy.md) grants `read` on `github-apps/+/webhook` and nothing else (the App's private key is at `github-apps/<app>/key`, which it does not reach). No error holds a URL, a path, a token or a secret.

Tests: `cargo test -p orch-github-apps`. The OpenBao reader runs against an in-process stand-in written from OpenBao's documented API.
