# orch-leaf

The orchestrator's own signing leaf ([ADR 0126](../../../docs/architecture/09-architecture-decisions.md), adam-rs ADR 0110). A certificate of kind `orchestrator` for a key the process makes in memory. The crate also signs the calls the process makes in its own name. A thin layer over `adam-leaf` and `adam-cose-stream` (git dependencies on `vaam-apps/adam-stream`, pinned by full sha beside the adam-rs crates). So the orchestrator's crates share one holder. It also uses `base64`, `url`, `thiserror`, `tokio`, `tracing`, and no other workspace crate. [`orch-model-openai`](../model-openai/README.md) and the binary use it to sign calls.

See: [API at a glance](docs/api.md).
