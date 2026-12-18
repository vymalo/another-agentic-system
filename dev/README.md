# Local development stack

One command starts the whole system on your machine, **offline and deterministic**. It brings up the chat UI, the orchestrator, Postgres and the default agent (adam-coder) with a scripted model, GitHub, git remote and CI. A chat and a researcher agent come too, behind a real sign-in against a mock issuer. No account, no API key, no network after the images are built. Every credential is a dummy, and every port is bound to `127.0.0.1`.

```sh
docker compose --profile app up --build
```

## Parts

- [What you need](readme/needs.md) and [ports](readme/ports.md)
- [Start it](readme/start.md), and [two stacks side by side](readme/stacks.md)
- [Where things are](readme/where.md), [continued](readme/where-2.md)
- [Share a chat with a developer](readme/export.md)
- [Connect Claude Code over MCP](readme/mcp.md)
- [A team chat](readme/team.md) and [the notification scenario](readme/notify.md)
- [Sections kept in the owner's private repository](readme/not-here.md)
