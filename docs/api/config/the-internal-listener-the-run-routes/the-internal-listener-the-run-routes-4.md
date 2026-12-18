# The orchestrator's configuration file: The internal listener (the run routes) (4 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

The `{run}` of every route is adam's A2A task id. A run pod carries it as the annotation `adam.vymalo.com/run-id` (its label `adam.vymalo.com/run`
is a 12-hex hash the broker does not accept): the meter reads `metadata.annotations["adam.vymalo.com/run-id"]`, asks
`GET /internal/runs/{run}/account` and is answered `{"accountId"}`. A run that **ended** is still answered for 24 hours (its binding is kept as a
tombstone that no lease reads, swept by the next end after that), because a pod lives up to 900 s idle after its job and the meter backfills up to 24 hours.
