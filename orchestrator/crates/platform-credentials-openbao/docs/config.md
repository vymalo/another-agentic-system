# Configuration

`OpenBaoPkiConfig::new(address, auth_role, pki_mount, pki_role, spiffe_id)` and its public fields; the binary reads them from `provisioner.credentials` ([config](../../../../docs/api/config/provisioner.md#provisioner)).

| Setting | Default | |
|---|---|---|
| `address` | none | OpenBao; `https` in the binary (`http` accepted for tests) |
| `ca_pem` | system roots | PEM certificates OpenBao's own certificate is also checked against |
| `kubernetes_mount` | `kubernetes` | the Kubernetes auth mount |
| `auth_role` | none | the role the pod's service account logs in as |
| `service_account_token_file` | the pod's own | read at each login |
| `pki_mount`, `pki_role` | none | the PKI mount and this certificate's own role |
| `spiffe_id` | none | `spiffe://<trust domain>/<path>`, plain form: the one name the leaf must carry |
| `ttl` | 86 400 s | at least 60 s; the role's `max_ttl` may cut it but must stay above `renewal_margin` |
| `renewal_margin` | 28 800 s | less than `ttl` |
| `timeout` | 5 s | one request to OpenBao |

A leaf shorter-lived than the margin is refused (it would renew at every call): set the role's `max_ttl`.

**Why a day and P-256.** No revocation list exists yet, so a leaf's life is the revocation window of a stolen one. A day is short without a renewal storm, and eight hours of margin give three tries. P-256 is the curve every platform listener reads and the cheapest per renewal. Both are defaults.
