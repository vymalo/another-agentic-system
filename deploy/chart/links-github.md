# The GitHub link in the chart

`orchestrator.links.github` renders `links.github` of the orchestrator's configuration (ADR 0064, [the keys](../../docs/api/config/links/links-4.md)).

Off by default: no `links` key and no property asked of the AWS secret. On, it needs the sealed store: `orchestrator.userSecrets` or an OpenBao store.

| Value | Renders | Rule |
|---|---|---|
| `clientId`, `redirectUris` | the same keys | Required. 1 to 8 redirect addresses |
| `clientSecretProperty` | `clientSecret` | The AWS property, mounted as a file. Never a value |
| `webUrl`, `apiUrl`, `leaseTtlSecs`, `leaseRenewMaxSecs`, `leaseRatePerMinute` | the same keys | `null` is not written: the orchestrator's default stands |
| `leaseRateLimit.backend` | `leaseRateLimit.backend` | Empty: `postgres` with `orchestrator.replicas` above 1, else `memory` |
| `leaseRateLimit.redis.urlProperty`, `cluster`, `prefix` | `leaseRateLimit.redis` | Only with `backend: redis` |

The render refuses what the orchestrator refuses. The agents' `leaseKey` (the `person` section) is not rendered.
`render-check.sh` asserts the render and each refusal. Layer `tests/links-github.values.yaml` to try it.
