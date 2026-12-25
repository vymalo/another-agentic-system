# A2A extensions: tiers and relay

Part of [the extension index](extensions.md#the-table).

| Extension | URI suffix | Status | What it is for | Contract |
|---|---|---|---|---|
| **Access tier** | `access-tier/v1` | 🧪 experimental · built on every side, proven on mocks; not yet met in a scenario against the real coder ([ADR 0061](../architecture/09-architecture-decisions.md)) | What the agent may do on its own for one message: `plan`, `edits`, `auto`, `bypass`. | [`access-tier-v1.md`](access-tier-v1.md) |
| **Network tier** | `network-tier/v1` | 🧪 experimental · built in the orchestrator and the web, proven on mocks; no agent lists it yet | How much network what the agent runs may reach for one message: `offline`, `allow-list`, `open`. | [`network-tier-v1.md`](network-tier-v1.md), ADR 0062 |
| **Model relay** | `model-relay/v1` | 🧪 experimental · built 2026-12-25, off by default ([as built](model-relay-v1/as-built.md)); for agents that are not adam; proven on mocks | The agent's model calls go to the orchestrator, which signs and forwards them, records usage, enforces a budget and serves the person's pick. No model key in A2A. | [`model-relay-v1.md`](model-relay-v1.md), ADR 0063 |
