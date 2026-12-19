# Artifacts, secrets and credentials

Back to [adapters](../05-orchestrator-adapters.md).

| Crate | What it is | Implements |
|---|---|---|
| `orch-artifacts-fs` | Files in a directory: temp file, fsync, rename. For development and one node. | `ArtifactStore`, `PersonFiles` |
| `orch-artifacts-s3` | Files in S3 or a compatible server. The production store. | `ArtifactStore`, `PersonFiles` |
| `orch-secrets-pg` | A person's secrets in the orchestrator's Postgres, sealed with AES-256-GCM, with key rotation. | `SecretStore`, `VaultStore` |
| `orch-secrets-openbao` | A person's secrets in an OpenBao or Vault KV v2 mount. | `SecretStore` |
| `orch-github-apps` | A GitHub App found by its hook in the platform's registry, its webhook secret read (read only) from OpenBao, and the Kombi an event is for. | `GithubAppRegistry`, `GithubTargets` |
| `orch-model-keys-openbao` | A person's own model key, **written** to OpenBao KV v2 and never read: write, destroy a version, delete the path. The model gateway is the one reader. | `ModelKeyVault` (write only) |
| `orch-credential-broker` | Keeps the credentials of a person's MCP servers, runs OAuth with PKCE and refresh, lends short leases. | `CredentialBroker`, `RunLeases`; uses `SecretStore`, `UserToolServerStore` |
| `orch-link-github` | Links a person's GitHub account (GitHub App user authorization, PKCE, expiring tokens); revokes the grant on unlink. | `LinkFlow` |
| `orch-signup-hook` | The operator's sign-up check: one HMAC-signed HTTPS request per person, allow or deny. No redirect, short timeout, every failure refuses. | its own `SignupHook`, held by the gate in `orch-app` |
| `orch-platform-credentials-openbao` | The orchestrator's workload certificate from an OpenBao PKI, renewed before expiry. | `PlatformClientCertificates` |
