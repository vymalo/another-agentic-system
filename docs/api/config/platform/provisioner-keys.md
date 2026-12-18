# provisioner: keys and credentials

| Key | Meaning |
|---|---|
| `url` | the Platform API's base URL: `http` or `https`, a host, no user name or password |
| `kinds` | the kinds made for each person: `coder` (the only kind; `workspace` and `factory` were removed 2026-11-30), listed once |
| `forms.<kind>` | the agent form of each kind in `kinds` (the platform's form without `name`, `owner`, `account`, `suspend`, which the orchestrator sets); one per kind, none for an unlisted kind |
| `credentials` | what the orchestrator presents; two types |
| `requestTimeoutSecs` | one request to the platform, 1 to 60, `5` |
| `readyTimeoutSecs` | how long to wait for a made or resumed agent, 1 to 600, `120`. **The bound of a person's message path**: the application gives up at it (an adapter that does not is backstopped 10 s later) with the 503 above. It also bounds how long a routed row waits for its agent in the dispatcher |

`credentials.type: dev-oidc` is the OAuth `client_credentials` grant for the local stack's `mock-oidc`: `tokenUrl`, `clientId`, `clientSecret` (`{ env }` / `{ file }`), optional `user`, `audience`, `roles` (the token must carry `platform:agents.own`). A development adapter.
