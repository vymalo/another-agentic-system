# 6. If it stops

Part of [Deploy to a cluster](../deploy.md).

| You see | Look at |
|---|---|
| An `ExternalSecret` not `Ready` | `kubectl -n another-agentic-system describe externalsecret NAME`: a missing property, or the store |
| The orchestrator pod in `ContainerCreating`, `FailedMount` says a secret is missing | `describe pod NAME`. It mounts `another-agentic-orchestrator` and `another-agentic-db-app` (CloudNativePG makes it) as files |
| `chat` or `oauth2-proxy` in `CreateContainerConfigError` | `describe pod` names the Secret; they read theirs as environment variables |
| The orchestrator exits with code 78 | its log names the refused configuration key |
| The orchestrator never becomes ready | `/readyz` answers 503 until it has the issuer's keys: can the pod reach `auth.issuer`? |
| Keycloak refuses the redirect | the redirect URI must be `https://` + `host` + `/oauth2/callback` ([step 2](keycloak.md)) |
| Sign-in works, access is refused | the user needs the client role `user` and **Email verified** |
| A new secret value has no effect | pods read secrets once, at start: [restart them](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-aws-secret) |
