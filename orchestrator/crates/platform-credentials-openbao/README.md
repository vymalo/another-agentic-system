# orch-platform-credentials-openbao

`PlatformClientCertificates` from an OpenBao PKI secrets engine: the orchestrator's workload certificate, the identity it presents to the Platform API on the TLS connection ([ADR 0110](../../../docs/architecture/09-architecture-decisions.md)).

An adapter of the `PlatformClientCertificates` port in [`orch-ports`](../ports/README.md) ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). The port is an additive sibling of `PlatformCredentials` (a bearer token), never a fallback: a provisioner is built with one mode. [`orch-provisioner-platform`](../provisioner-platform/README.md) asks this adapter before every request and presents the certificate. The binary composes the two (feature `provisioner-platform`, `provisioner.credentials.type: openbao-pki`). No OpenBao crate is a dependency (ADR 0007): it speaks HTTP and JSON.

This certificate has one use. It is not the one that signs prompts: that is another PKI role, key and lifetime.

![Issue flow](docs/issue.svg)

- [Issuing and checking the leaf](docs/issue.md)
- [Renewal and failures](docs/renewal.md)
- [Configuration](docs/config.md) and [the OpenBao side](docs/openbao-side.md)
- [Tests](docs/tests.md)
