# Permissions: agents and threads

| Permission | What it lets the person do |
|---|---|
| `agent.read` | See an agent in `GET /api/agents`, read its AG-UI capabilities, see `GET /api/registry`. Limited to the role's `agents` and, for a registry agent, its [audience](agent-audience.md) |
| `agent.invoke` | Start a thread on an agent, send a message to a thread on it (a fork too), mention it, attach a server for it. Same limits |
| `thread.read` | Read a thread (`GET /api/threads/{id}`, export, branches, AG-UI stream) and list one's own. Over the person's own threads |
| `thread.write` | Start a thread, send, answer, cancel, rename, describe, fork. Over one's own threads |
