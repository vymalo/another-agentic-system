# provisioner: the OpenBao certificate

With `credentials.type: openbao-pki` the orchestrator logs in to OpenBao with its service-account token. It has the PKI role sign a request with a key made in memory. It **checks the certificate it gets back**: our key, client authentication and not server authentication, exactly the one `spiffeId`, valid now. It presents the certificate on the TLS connection to the platform and renews it before it expires.

**If it cannot have a certificate, it sends nothing.** A message that needs the person's agent then fails as an unavailable or refused platform, never as an unauthenticated call. It never falls back to a token. No key, request, certificate or token is in an error, a log line or `--print-config`. The OpenBao and Kubernetes auth roles it needs are in [ADR 0110](../../../architecture/09-architecture-decisions.md) and the crate's [README](../../../../orchestrator/crates/platform-credentials-openbao/README.md). **Status: unverified against a live OpenBao or platform** (tested against a stand-in of OpenBao and a real TLS listener).

In the Helm chart the pod has no service-account token of its own. The chart mounts a projected one and sets `credentials.serviceAccountTokenFile` to it. It also mounts `caFile` and `serverCaFile` from `orchestrator.provisioner.caBundles` ([chart README](../../../../deploy/chart/README.md)).
