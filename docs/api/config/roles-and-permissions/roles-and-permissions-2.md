# The orchestrator's configuration file: Roles and permissions (2 of 18)

[All parts](../roles-and-permissions.md)

The first tab is what an absent `auth.roles` means (the built-in roles). The built-in `admin` is a `user` that also holds `admin`, which is
operational and gives no access to what people wrote (see below): since [ADR 0039](../../../architecture/09-architecture-decisions.md)
(2026-10-03) **no role reads or acts on another person's thread**. A deployment that wants Keycloak groups to decide, and
nobody else in, writes the second:

::: code-group

```yaml [built-in roles]
auth:
  defaultRole: user
  roles:
    user:  { permissions: [agent.read, agent.invoke, thread.read, thread.write, thread.share, thread.delete, artifact.read], scope: own, agents: ["*"] }
    admin: { permissions: [agent.read, agent.invoke, thread.read, thread.write, thread.share, thread.delete, artifact.read, admin], scope: own, agents: ["*"] }
```
