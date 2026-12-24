# Free ports

Part of [Local development](../README.md). All on `127.0.0.1`. Each has a variable if it clashes (see [`.env.example`](../../.env.example)): `EDGE_PORT`, `MOCK_OIDC_PORT`, `POSTGRES_PORT`, `CODER_PORT`, `CHAT_PORT`, `RESEARCHER_PORT`, `BROWSER_PORT`, `RUSTFS_PORT`, `MOCK_*_PORT`, `GIT_SERVER_PORT`.

| Port | What |
|---|---|
| **8080** | the edge: chat, API, MCP, webhooks |
| 5432 | Postgres |
| 8081 to 8083 | the mock agents |
| 8085 | the mock GitHub MCP server |
| 8090 | the coder; 8091 to 8093 its model, GitHub and git mocks |
| 8094 | the chat's and researcher's model |
| 8096 | the mock web search |
| 8097, 8098 | the chat, the researcher |
| 8099 | the mock issuer |
| 8100 | the browser; 9000 RustFS |
| 8109 | the mock GitHub that knows people (`mock-github-person`) |
