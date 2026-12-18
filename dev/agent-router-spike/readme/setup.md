# What the scenario builds, 1 to 5

Part of the [S9 scenario](../README.md). It runs on a kind cluster, nothing else:

1. **Envoy Gateway v1.10.0** with Agent Router's values file (vendored), then **Agent Router v1.3.0** (CRDs chart, controller). Every chart is pinned by version and OCI digest in `UPSTREAM`; the script refuses a different digest.
2. **Authorino** through its operator, pinned by the tarball's SHA-256 (`0.25.4`; its `RELATED_IMAGE_AUTHORINO` is `quay.io/kuadrant/authorino:v0.26.4`, the version verified). TLS on the ext-auth hop is off: Envoy Gateway v1.10's `extAuth.grpc` has no TLS field (*verified 2026-11-24*).
3. A **WireMock model gateway** (`manifests/10-gateway.yaml`): an OpenAI-compatible endpoint pinned by tag and digest. Its journal (`/__admin/requests`) is the observable: every request that reached it, with its headers.
4. A **mock of the broker's lease route** (`manifests/15-broker.yaml`): `GET /internal/runs/<run>/lease` answers `{"token","accountId","expiresAt"}` only with the injector's own token, and records the run. `expired-run` answers `410 lease_expired`, `absent-run` `404 run_not_bound`. It stands where the orchestrator's internal listener stands.

Next: [5 and 6](setup-2.md).
