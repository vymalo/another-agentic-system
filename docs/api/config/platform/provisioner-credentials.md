# provisioner: the OpenBao certificate keys

`credentials.type: openbao-pki` is **the orchestrator's workload certificate** ([ADR 0110](../../../architecture/09-architecture-decisions.md)), presented on the TLS connection with no `Authorization` header. `url` must be `https`; **no secret is resolved**.

| `credentials.` key | `openbao-pki` |
|---|---|
| `address` | required: an `https` URL with a host and no user name, password, query or fragment; the pod's service-account token goes to it |
| `caFile` | none; PEM certificates OpenBao's certificate is also checked against; read at startup, relative to the file's directory |
| `kubernetesMount` | `kubernetes`: the Kubernetes auth method's mount |
| `authRole` | required: the role of that method the pod's service account logs in as |
| `serviceAccountTokenFile` | the pod's own (`/var/run/secrets/kubernetes.io/serviceaccount/token`); absolute, **read at each login** so a rotated token is used |
| `pkiMount`, `pkiRole` | required: the PKI engine's mount and **this certificate's own role** (client authentication only; not the prompt-signing role) |
| `spiffeId` | required: `spiffe://<trust domain>/<path>`, the one name the certificate must carry |
| `ttlSecs` | 60 to 604800 (`86400`): the life asked of each certificate; the role's `max_ttl` may cut it |
| `renewalMarginSecs` | 1 to 604799 (`28800`), **less than `ttlSecs`**: renewed, with a new key, once this long is left |
| `serverCaFile` | none; PEM certificates the platform's listener is checked against, besides the system's roots |
