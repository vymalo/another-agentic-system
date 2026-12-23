# Metrics

`GET /metrics` answers every metric the orchestrator exports, as Prometheus text (version 0.0.4). Every role serves it, `worker` too, so each process can be scraped. A store that cannot answer gives 503 `store unavailable`.

No label holds a person, a thread, a key, a token or a secret. A label is one of a closed set, or the id of a configured agent.

## Reading the tables

- **store**: every replica reads the value from the database, so all agree. Aggregate with `max`.
- **process**: counted since the process started. A counter restarts at 0 (use `rate()`). Aggregate with `sum`.
- A counter with a closed label lists every value, at 0 before its first event. A histogram lists a series after its first observation.

## The metrics

- [Load](metrics/load.md): outbox, slots, pools, streams.
- [Time and drops](metrics/time.md): durations, folding, dropped input.
- [Threads and history](metrics/threads.md): threads, history, deletion, retention, sharing, cloud agents.
- [Usage, keys and schedules](metrics/usage-keys-schedules.md): usage reports, API keys, schedules, answer reports.

The orchestrator exports no metric of the edge or the database server. Scrape those from their own endpoints.
