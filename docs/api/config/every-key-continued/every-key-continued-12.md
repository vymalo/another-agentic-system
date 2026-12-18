# The orchestrator's configuration file: Every key (continued) (12 of 13)

[All parts](../every-key-continued.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `auth.roles.<role>.maxTier` | `plan` \| `edits` \| `auto` \| `bypass`; none (the default): no cap. The highest [access tier](../../access-tier-v1/7-the-orchestrator.md#8-roles-and-the-web) a person with this role may pick for a message ([ADR 0061](../../../architecture/09-architecture-decisions.md)): a **ceiling, not a permission** (it is not in `permissions`), and only with a role that holds `agent.invoke` (otherwise exit 78 naming the key: it would do nothing). A value outside the four is exit 78 naming the key. For an agent, a person with several roles has the highest cap of the roles that let them invoke **it**, and one of those roles without a cap leaves them none. A message that names no tier is sent under the highest tier of the agent not above the lower of its default and the cap | — | now (ADR 0061) |
| `auth.defaultRole` | a role of `auth.roles`, or `null` for none. Absent: `user` when `auth.roles` is absent (the built-ins, so a deployment that configures nothing is as it was), `null` when `auth.roles` is given. The one key where `null` is a value | — | now (S15) |
