# The orchestrator's configuration file: provisioner (7 of 7)

[All parts](../provisioner.md)

With `credentials.type: openbao-pki`, `url` must be `https` and **no secret is resolved**: the identity is the pod's. The
orchestrator logs in to OpenBao with its service-account token, has the PKI role sign a request with a key made in memory,
**checks the certificate it gets back** (our key, client authentication and not server authentication, exactly the one
`spiffeId`, valid now), presents it on the TLS connection to the platform and renews it before it expires. **If it cannot have a
certificate, it sends nothing** (a message that needs the person's agent then fails as an unavailable or refused platform, never
as an unauthenticated call), and it never falls back to a token. No key, request, certificate or token is in an error, a log line or
`--print-config`. The OpenBao role and the Kubernetes auth role it needs are in
[ADR 0110](../../../architecture/09-architecture-decisions.md) and the crate's
[README](../../../../orchestrator/crates/platform-credentials-openbao/README.md). **Status: unverified against a live OpenBao or platform**
(tested against a stand-in of OpenBao and a real TLS listener).
