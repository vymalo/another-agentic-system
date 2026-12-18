# Access tier: 8. Roles

Part of [access tier (v1)](../access-tier-v1.md).

One optional line caps the highest tier a role may pick:

```yaml [orchestrator.yaml]
auth:
  roles:
    chat-only: { permissions: [agent.read, agent.invoke, thread.read, thread.write], agents: [chat], maxTier: auto }
```

- `maxTier` is one of the four. Absent: no cap. The built-in `user` and `admin` have none, and there is no default cap.
- A person's cap for an agent is the highest cap of the roles that let them invoke it. If one of those roles has no cap, the person has none ([`config.md`](../config/roles-and-permissions/every-key-continued.md#roles-and-permissions)). A role that cannot invoke the agent neither lifts nor sets it.
- `maxTier` on a role without `agent.invoke` is refused at startup. A value outside the four is exit 78, naming the key. It is a ceiling, not a permission.
- `GET /api/me` has `maxTier`, a hint and never a check ([`chat.cstack`](../../../orchestrator/schema/chat.cstack)). Roles may differ by agent, so the web does not draw its chip from it.
- The capabilities document carries the cap for the selected agent: `custom[<uri>] = {tiers, default, maxTier?}`, absent when no role caps it.

The orchestrator checks the cap each time it writes a message ([section 6](orchestrator-messages.md)).
