# Where the mocks are

Part of [Local development](../README.md), after [where things are](where.md).

| What | URL | Notes |
|---|---|---|
| The mocks' journals | http://127.0.0.1:8091/__admin/requests (the coder's model), :8094 (chat and researcher model), :8092 (GitHub), :8085 (GitHub MCP), :8081 (mock agent), :8083 (verifier) | What each was asked; `/unmatched` for what it did not know |
| The git remote | http://127.0.0.1:8093/local/sandbox.git | Seeded (with `local/library.git`, read only by a workspace's second repository). The coder's branches and its `scratch/` repositories are here; `/__repos/` lists them as JSON |
| The mock web search | http://127.0.0.1:8096/mcp (bearer `dev-search-token`), `/__journal` | An MCP server with one canned `web_search` tool |
| The mock push service | https://127.0.0.1:8107 (`GET /__admin/deliveries`) | A Web Push service with the stack's own CA: [notifications](notify.md) |
