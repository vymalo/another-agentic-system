# What else a deployment can read

Part of [Logs and traces](../logs-and-traces.md).

- **Kubernetes events.** `kubectl describe pod` and `get events` show a failed mount, an unsynced `ExternalSecret` or a probe's refusals. The orchestrator's log never runs if the pod does not start ([If it stops](../../deploy/if-it-stops.md)).
- **`/metrics`.** Served on the same listener, no identity ([`lib.rs`](../../../../orchestrator/crates/api/src/lib.rs)). **The chart configures no scrape**: the reference deployment had no Prometheus. Scraping pods directly is possible, *unverified*.
- **The files host's access log.** Caddy logs it safely: query string emptied, `Referer` dropped, `Authorization` `REDACTED`, since a presigned URL is a working link ([files host](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-files-host-adr-0058)).
- **Traefik's access log, if the cluster turns it on.** The chart adds none, and the edge's Caddyfile has no `log` directive ([`Caddyfile`](../../../../deploy/chart/files/Caddyfile)). **Whether your Traefik logs paths is *unverified*.** It matters before public sharing: a share token is in the path, so such a log lists working links ([sharing](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#sharing-a-thread)).

Config keys: [config](../../../api/config.md). What the chart lacks: [Unverified](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#unverified).
