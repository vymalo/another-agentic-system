# The orchestrator's configuration file: provisioner (5 of 7)

[All parts](../provisioner.md)

| Key | Meaning |
|---|---|
| `credentials.caFile` | `openbao-pki`, none. A file of PEM certificates OpenBao's certificate is also checked against, besides the system's roots; read at startup, relative to the file's directory. |
| `credentials.kubernetesMount` | `openbao-pki`, `kubernetes`. The Kubernetes auth method's mount. |
| `credentials.authRole` | `openbao-pki`, required. The role of that method the pod's service account logs in as. |
| `credentials.serviceAccountTokenFile` | `openbao-pki`, the pod's own (`/var/run/secrets/kubernetes.io/serviceaccount/token`). An absolute path, **read at each login**, so a rotated token is used. |
| `credentials.pkiMount`, `credentials.pkiRole` | `openbao-pki`, required. The PKI engine's mount and **this certificate's own role** (client authentication only; not the prompt-signing role). |
| `credentials.spiffeId` | `openbao-pki`, required. `spiffe://<trust domain>/<path>` in its plain form: the one name the certificate must carry. |
| `credentials.ttlSecs` | `openbao-pki`, 60 to 604800 (default 86400). The life asked of each certificate; with no revocation list, a certificate's life is its revocation window. The role's `max_ttl` may cut it. |
