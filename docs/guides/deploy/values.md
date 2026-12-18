# 4. The values

Part of [Deploy to a cluster](../deploy.md). Save as `my-values.yaml` what has no default, or the default of another deployment:

```yaml [my-values.yaml]
# Placeholders: replace every value. Keys: deploy/chart/README.md.
host: agentic.example.com
auth:
  issuer: https://keycloak.example.com/realms/my-realm
ingress:
  clusterIssuer: my-cluster-issuer
database:
  storage:
    storageClass: my-storage-class
orchestrator:
  artifacts:
    storageClass: my-storage-class
model:
  baseUrl: https://models.example.com/v1
chat:
  model: my-model-name
# A list replaces the default, which also names the coder (a separate chart).
agents:
  - id: chat
    name: Chat
    cardUrl: 'http://{{ include "agentic.fullname" . }}-chat.{{ .Release.Namespace }}.svc:8080/.well-known/agent-card.json'
    tokenEnv: CHAT_A2A_TOKEN
externalSecrets:
  secretStoreRef: {name: my-secret-store, kind: ClusterSecretStore}
  key: my/secret/path
```

`host` has no `https://`; `auth.issuer` no trailing slash. For another ingress class set `ingress.className`. [All keys](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#values); [adding the coder](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-coder).

Next: [check the file](check-values.md).
