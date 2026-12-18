# The orchestrator's configuration file: agents (5 of 15)

[All parts](../agents.md)

| Key | Type, default | When |
|---|---|---|
| `leaf.source` | `none` (default), `issuer` or `files` | `issuer` asks the deployment's identity provider (a certificate request and the pod's projected service-account token, `leaf/v1`); `files` reads a PEM chain and a PKCS#8 key, for tests and for operators with their own tooling |
| `leaf.issuerUrl` | `issuer`, required: an absolute `http` or `https` URL with a host, and no user name, password, query or fragment | the identity provider's in-cluster address |
| `leaf.issuerAudience` | `issuer`, `another-idp` | the identity provider's name, the audience of the projected token |
| `leaf.tokenPath` | `issuer`, `/var/run/secrets/another/issuer/token` | where the kubelet projects the token; read at every request because the kubelet rotates it |
| `leaf.chainFile`, `leaf.keyFile` | `files`, both required | a PEM chain with the leaf first, and the leaf's PKCS#8 key |

In the Helm chart, `orchestrator.leaf.enabled` writes `leaf.source: issuer`. It projects the token (600 seconds, audience
`orchestrator.leaf.audience`) at the default `tokenPath`. The pods run as their own service account (`orchestrator.serviceAccount`). The
identity provider's allow-list names `<namespace>/<service account>` ([chart page](../../../../deploy/chart/leaf.md)).
