# The orchestrator's configuration file: sharing (3 of 14)

[All parts](../sharing.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `sharing.rateLimit.perLinkPerSecond` | 1 to 1000, `10`; requests a second to one link's public routes. Only with `mode: public` | — | now |
| `sharing.rateLimit.totalPerSecond` | 1 to 10000, `100`; requests a second to all links together. An answer of 404 costs this bucket five tokens instead of one, so guessing tokens is throttled | — | now |
| `sharing.rateLimit.streamsPerLink` | 1 to 100, `5`; open public streams of one link | — | now |
| `sharing.rateLimit.streamsTotal` | 1 to 1000, `50`; open public streams in all | — | now |
| `sharing.rateLimit.backend` | `memory` (default) or `postgres`; where the request buckets are kept. `memory`: each replica counts for itself. `postgres`: one count for all replicas, in the orchestrator's database; a database that cannot answer makes the public routes answer `503`. Open streams are always per process. Only with `mode: public` | — | now |
