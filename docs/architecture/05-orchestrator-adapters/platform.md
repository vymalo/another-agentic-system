# Push and platform

Back to [adapters](../05-orchestrator-adapters.md).

| Crate | What it is | Implements |
|---|---|---|
| `orch-push-webpush` | One push to a Web Push or UnifiedPush endpoint: VAPID, `aes128gcm`, `TTL`, `Urgency`, `Topic`. Feature `push-webpush`, on by default; built when `push` is configured. The dispatcher and the test push send through it. | `PushSender` |
| `orch-registry-platform` | Reads the platform's `agent-registry/v1` linkset live; fails closed. | `AgentRegistry` |
| `orch-provisioner-platform` | Makes, resumes and waits for a person's agent through the Platform API owner routes. | `AgentProvisioner` |
| `orch-provisioner-dac-plane` | Provisions a person's agent record through the dac-plane Surface API v1. | `AgentProvisioner` |

The last three talk to another-agentic-platform, the optional agent host, or to dac-plane.
