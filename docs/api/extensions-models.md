# A2A extensions: models and modes

Part of [the extension index](extensions.md#the-table), which says what the columns mean.

| Extension | URI suffix | Status | Defined by, served by | Used by | What it is for | Contract, decided in |
|---|---|---|---|---|---|---|
| **Model pick** | `model-pick/v1` (model), `reasoning/v1` (effort) | ✅ built · built on both sides ([ADR 0086](../architecture/09-architecture-decisions.md)) | the orchestrator reads and sends it | agents that offer a choice of model or level | A model alias (`fast`, `deep`) and a reasoning level, picked per thread or message. **Not a hint:** an unlisted pick is `422`. Message beats thread beats agent default. | [`model-pick-v1.md`](model-pick-v1.md), ADR 0086 |
| **Reasoning** | `reasoning/v1` | ✅ built · adam's own; built on both sides | adam-rs writes it; the orchestrator reads and sends it | agents whose model takes a level | The reasoning level for one message, from the levels the card lists. Travels with `model-pick/v1`. | adam-rs ADR 0063, [`model-pick-v1.md`](model-pick-v1.md), [ADR 0086](../architecture/09-architecture-decisions.md) |
| **Agent mode** | `agent-mode/v1` | 🚧 planned · adam built, the orchestrator's side not yet ([ADR 0109](../architecture/09-architecture-decisions.md)) | adam-rs writes it; the orchestrator reads, checks and sends it | agents with modes (`build`, `plan`) | A way of working the agent defines, picked per thread or message. **Not a hint:** an unlisted mode is `422`. The tier caps every mode. | [`agent-mode-v1.md`](agent-mode-v1.md), ADR 0109 |
