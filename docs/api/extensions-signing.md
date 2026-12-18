# A2A extensions: signing

Part of [the extension index](extensions.md#the-table), which says what the columns mean.

| Extension | URI suffix | Status | Defined by, served by | Used by | What it is for | Contract, decided in |
|---|---|---|---|---|---|---|
| **Prompt statement** | `prompt-statement/v1` | ⚠️ partial · adam's own; the orchestrator's side is built, **not proven against a real gateway's verifier** ([ADR 0087](../architecture/09-architecture-decisions.md)) | adam-rs writes it | agents whose model calls are signed or billed per person | The person's signed prompt and its binding, in a message's metadata, forwarded on each model call. | adam-rs ADR 0077, [`prompt-statement-v1.md`](prompt-statement-v1.md) |
| **Signed turns** | `signed-turns/v1` | 🚧 planned · nothing built on either side ([ADR 0111](../architecture/09-architecture-decisions.md)) | adam-rs writes the rows; this system writes what a client does with them | adam agents that sign their history; the orchestrator | The rows a task committed, each with a detached JWS and chain. The orchestrator verifies them, refuses a failing row, stores the rest and sends them back on a fork. | [`signed-turns-v1.md`](signed-turns-v1.md), ADR 0111, adam-rs ADR 0068 |
