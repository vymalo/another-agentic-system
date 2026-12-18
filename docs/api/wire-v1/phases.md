# The wire: phases

Each phase is one pull request in each repository it touches. Order and guardrail: [the agents' page](../../../.agents/docs/api/wire-v1.md#phases).

| Phase | What changes |
|---|---|
| 0 | The design, here and in adam-rs and the platform. No code. |
| 1 | Guardrails: a list of today's JSON paths that may only shrink, and a test recording each first-party request. |
| 2 | Parts on the compact wire; the chart's own agents move to `wire: compact`. |
| 3 | Thread tools over the compact signed wire. |
| 4 | The web sends plain CBOR and reads CBOR answers. |
| 5 | The broker, the provisioner and utility model calls leave JSON. |
| 6 | Refusals follow `Accept`; file keys and presigned URLs; an in-process verifier for `/rpc`. |
| 7 | Enforcement for first-party credentials, once the JSON path list is empty. |
