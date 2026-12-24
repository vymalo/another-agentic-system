---
sidebarTitle: "Contracts: service and operation"
---

# API contracts: the service and its operation

[Status icons](README.md#status-icons).

::: in-depth Every contract page: what it is, and its status

| Page | What it is | Status |
|---|---|---|
| [extensions](extensions.md) | **Start here:** every A2A extension in one table | Index; each page has its own status |
| [chat.cstack](../../orchestrator/schema/chat.cstack), [public.cstack](../../orchestrator/schema/public.cstack) | The chat API as CrateStack schemas (ADR 0125) | 🧪 experimental |
| [agui](agui.md) | The AG-UI 1.0 binding and A2UI | ✅ built · Built |
| [api-catalog](api-catalog.md) | `/.well-known/api-catalog` (ADR 0117) | ✅ built |
| [webhooks](webhooks.md) | CI results by webhook | 🧪 experimental · Built |
| [wire-v1](wire-v1.md) | The wire of every endpoint (ADR 0130) | 🚧 planned · not built |
| [signup](signup.md) | The invite-only gate | ✅ built |
| [limits](limits.md) | Limits on runs, messages, tokens | ✅ built |
| [signup-hook](signup-hook.md) | The sign-up verification hook | ✅ built |
| [kill-switch](kill-switch.md) | Stop one person from starting new work | ✅ built |
| [safety-stops](safety-stops.md) | A run the agent's host stopped: the record, the line and the alert | ✅ built |
| [answer-reports](answer-reports.md) | A bad answer reported; kept 90 days | ✅ built |
| [comments](comments.md) | Comments and pins on a thread; the `vymalo.comment` activity | ✅ built, with the agent's `comment.*` tools |
| [client-version](client-version.md) | The minimum application version | **Built**; off by default |
| [config](config.md) | The YAML configuration file (ADR 0034, 0035) | Built |
| [`examples/`](examples/README.md) | Golden transcripts that tests pin | Built |

:::
