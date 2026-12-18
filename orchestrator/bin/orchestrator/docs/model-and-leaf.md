# The model endpoint and the leaf

## Model endpoint

`models.endpoints.default.baseUrl` is the model gateway (up to `/openai/v1`). The binary holds no model key: `ORCH_MODEL_API_KEY`, or `apiKey` in the file, stops startup (ADR 0123). The orchestrator signs each utility call in process with its own leaf (ADR 0126). With no leaf source it makes no call and says so at start. The run-lease broker's credentials are `NoCredentials`, so its model-lease route lends none.

## The orchestrator's own leaf

`leaf.source` is `none` (default), `issuer` or `files` ([reference](../../../../docs/api/config/agents/leaf.md)).

1. `main` makes the process undumpable (`PR_SET_DUMPABLE` 0, Linux).
2. `orch-leaf` asks the source for a leaf of kind `orchestrator`.
3. It renews at two thirds of the leaf's life, with a new key kept in memory.

With a source, `/readyz` is 503 until the first leaf arrives and after the last one ended.
