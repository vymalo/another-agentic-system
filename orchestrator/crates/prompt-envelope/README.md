# orch-prompt-envelope

The person's prompt envelope, as the orchestrator checks and forwards it ([ADR 0087](../../../docs/architecture/09-architecture-decisions.md), the owner's decision of 2026-12-03). A signing client's device signs each prompt: a `COSE_Sign1` whose payload is `p = SHA-256(CBOR[agent, content_sha256, msg, props_sha256, thread])`. The orchestrator signs nothing and does no cryptography: it checks the envelope's shape and `iat`, recomputes `p` from the request as it arrived, and forwards the envelope with the preimage of `p` (the binding). The model gateway's verifier does the rest.

**Pure**: no I/O, no async, no clock (the caller gives `now`). **It never verifies a signature.**

Depends on `serde_json`, `sha2`, `base64`, `thiserror`, `ryu-js` (ECMAScript number printing) and, for tests only, `ciborium`; on no workspace crate. [`orch-api`](../api/README.md) and [`orch-surface-agui`](../surface-agui/README.md) call it at intake; [`orch-core`](../core/README.md) carries the result as `SignedPrompt`.

- [API at a glance](docs/api.md), [errors, who must sign, JCS](docs/api-more.md)
- [Tests](docs/tests.md)
