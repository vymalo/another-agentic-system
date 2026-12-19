# sharing: rate limits and notes

| Key | Type, default |
|---|---|
| `sharing.rateLimit.perLinkPerSecond` | 1 to 1000, `10`; requests a second to one link's public routes. Only with `mode: public` |
| `sharing.rateLimit.totalPerSecond` | 1 to 10000, `100`; requests a second to all links. An answer of 404 costs five tokens instead of one, so guessing tokens is throttled |
| `sharing.rateLimit.streamsPerLink` | 1 to 100, `5`; open public streams of one link |
| `sharing.rateLimit.streamsTotal` | 1 to 1000, `50`; open public streams in all |
| `sharing.rateLimit.backend` | `memory` (default), `postgres` or `redis`; where the request buckets are kept. `memory`: each replica counts for itself. `postgres`: one count for all replicas, in the orchestrator's database. `redis`: one count in the Redis of `redis`. A store that cannot answer makes the public routes answer `503`. Open streams are always per process. Only with `mode: public` |
| `sharing.rateLimit.redis` | Only with `backend: redis`, needed there. Same keys as [`links.github.leaseRateLimit.redis`](../people/links-rate-limit.md): `url` (**secret**), `cluster`, `caFile` (read at startup and by `--check`: an unreadable file, or one with no PEM certificate, is refused naming the key), and `prefix` (default `orchestrator:share:`). An unreachable Redis stops the process at startup naming `sharing.rateLimit.redis.url`. The [chart](../../../../deploy/chart/sharing-rate-limit.md) renders it |

The limits are per process unless `backend` is `postgres` or `redis`, and the numbers are the ADR's starting points, *unverified* under load. **`mode: public` always has the limiter**; the keys only tune it. The public routes are mounted behind it in every composition this binary makes. A composition of `orch-api` that builds none (`ApiConfig::public_limits: None`) serves them as the one 404. `ApiConfig::check` refuses it when the cap is `public` (exit 78). The limit comes before `public`, as the owner asked.

`sharing.secret` and `sharing.previousSecret` are secrets of the contract ([the secrets schema](../../../../orchestrator/crates/config/docs/secrets-schema.md) lists them all). `server.publicUrl` is the address a link is shown under (`<publicUrl>/s/<token>`); without it a link is the path `/s/<token>`. The cap is **not** in [`GET /api/config`](../file/get-api-config.md): the web learns it per person from `GET /api/me` (`sharing`: the cap when the person's roles hold `thread.share`, else `disabled`).
