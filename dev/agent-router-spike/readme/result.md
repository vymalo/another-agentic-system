# Result

Part of the [S9 scenario](../README.md). **ANR-662, 2026-11-24: it works; the injector stays Agent Router + Authorino.** Through Agent Router v1.3.0 on Envoy Gateway v1.10.0 with Authorino v0.26.4, an ext-auth `ok_response` header reaches the WireMock gateway. The leased provider key is `Authorization`, and the lease's `accountId` is `x-account-id`. No service of our own sits behind the port; the injector is the chart's objects. WireMock is practical in kind, as a Deployment with a mapping ConfigMap.

**ANR-667, 2026-11-25:** the identity half became a test. The AuthConfig authenticates with a real `kubernetesTokenReview` (a ServiceAccount's projected token, audience `spike`). The first case also sends its own `x-account-id` and asserts exactly one of each header, the leased values. Two controls prove a caller without an accepted token, and a lease with no account id, are refused before the gateway.

**A fail-open, now closed in the chart:** the broker refuses a lease (410 `lease_expired`, 404 `run_not_bound`). Authorino then has no metadata but still applies every `ok_response` header. So the gateway got `Authorization: Bearer` with an empty token. The chart's `AuthConfig` now denies a lease with no token (`authorization.lease`, selector `auth.metadata.lease.token`, `neq ""`). A run with no lease reaches no gateway.

Continued: [result-2](result-2.md).
