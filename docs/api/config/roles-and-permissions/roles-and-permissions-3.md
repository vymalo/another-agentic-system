# The orchestrator's configuration file: Roles and permissions (3 of 18)

[All parts](../roles-and-permissions.md)

```yaml [Keycloak groups]
auth:
  jwt: { issuer: https://idp.example/realms/main, audiences: [oauth2-proxy-client-id], rolesClaim: groups }
  roles:
    chat-users:  { permissions: [agent.read, agent.invoke, thread.read, thread.write, thread.share, thread.delete, artifact.read], agents: [chat, researcher] }
    chat-admins: { permissions: [agent.read, agent.invoke, thread.read, thread.write, thread.share, thread.delete, artifact.read, admin], agents: ["*"] }
  # no defaultRole: a token with neither group is refused (403)
```

:::

| Permission | What it lets the person do |
|---|---|
| `agent.read` | See an agent in `GET /api/agents`, read its AG-UI capabilities, see `GET /api/registry`. Limited to the role's `agents`, and for an agent the platform's registry lists, to its [audience](roles-and-permissions-15.md#who-may-use-a-platform-agent) |
| `agent.invoke` | Start a thread on an agent, send a message to a thread on it (a fork too), mention it, attach a server for it. Limited to the role's `agents`, and for an agent the platform's registry lists, to its [audience](roles-and-permissions-15.md#who-may-use-a-platform-agent) |
| `thread.read` | Read a thread: `GET /api/threads/{id}`, its export, its branches, its AG-UI stream, and list one's own (`GET /api/threads`). Over the person's own threads |
