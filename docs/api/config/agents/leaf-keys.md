# Every key: leaf sources

| Key | Type, default | Meaning |
|---|---|---|
| `leaf.source` | `none` (default), `issuer` or `files` | `issuer` asks the deployment's identity provider (a certificate request and the pod's projected service-account token, `leaf/v1`); `files` reads a PEM chain and a PKCS#8 key, for tests and operators with their own tooling |
| `leaf.issuerUrl` | `issuer`, required: absolute `http(s)` URL with a host, no user name, password, query or fragment | the identity provider's in-cluster address |
| `leaf.issuerAudience` | `issuer`, `another-idp` | the identity provider's name, the audience of the projected token |
| `leaf.tokenPath` | `issuer`, `/var/run/secrets/another/issuer/token` | where the kubelet projects the token; read at every request because it rotates |
| `leaf.chainFile`, `leaf.keyFile` | `files`, both required | a PEM chain with the leaf first, and the leaf's PKCS#8 key |

In the chart, `orchestrator.leaf.enabled` writes `leaf.source: issuer` and projects the token (600 seconds, audience `orchestrator.leaf.audience`) at the default `tokenPath`. The pods run as `orchestrator.serviceAccount`, and the identity provider's allow-list names `<namespace>/<service account>` ([chart page](../../../../deploy/chart/leaf.md)).
