# A2A extensions: conversation

The first rows, and the columns, are in [the index](extensions.md#the-table).

| Extension | URI suffix | Status | Defined by, served by | Used by | What it is for | Contract, decided in |
|---|---|---|---|---|---|---|
| **Child sessions** | `child-sessions/v1` | ✅ built · built on both sides; tried against the real agent ([what ran](child-sessions-v1/verified.md)) ([ADR 0072](../architecture/09-architecture-decisions.md)) | this system writes it; the agent serves it | adam agents with subagents | A helper the agent runs as a session: the client follows its rounds, talks to it, stops it and closes it, as a thread under the parent. | [`child-sessions-v1.md`](child-sessions-v1.md), ADR 0072 |
| **Commands** | `commands/v1` | 🧪 experimental · orchestrator, adam and the web's `/` menu built; ([ADR 0079](../architecture/09-architecture-decisions.md)) | this system writes it; the agent serves it | adam agents; the web's composer | The agent's own prompt templates, listed on its card, invoked as `/name` and expanded by the agent. | [`commands-v1.md`](commands-v1.md), ADR 0079 |
| **Locale** | `locale/v1` | ✅ built · built on every side; the language a person **picks** is ANR-957 ([ADR 0085](../architecture/09-architecture-decisions.md)) | the orchestrator reads and sends it | multilingual agents | The BCP 47 tag of the person's interface, a **hint** sent with each message. Never enforced. | [`locale-v1.md`](locale-v1.md), ADR 0085 |

The table goes on in [models and modes](extensions-models.md), [signing](extensions-signing.md) and [trust](extensions-trust.md).
