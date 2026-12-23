# The Keycloak files

Part of the [Keycloak README](../README.md).

| File | What | Apply |
|---|---|---|
| [`client-another-agentic.json`](../client-another-agentic.json) | the confidential client of oauth2-proxy | *Clients → Import client* |
| [`roles-and-groups.json`](../roles-and-groups.json) | client roles `user`, `admin`, and one per coder (`coder-vymalo`, `coder-stephane`), and [the dashboard's roles](platform-roles.md); groups `agentic-testers` (user), `agentic-admins` (user, admin), `agentic-coder-vymalo`, `agentic-coder-stephane` | *Realm settings → Action → Partial import*, after the client |
| [`client-another-agentic-cli.json`](../client-another-agentic-cli.json) | public, for scripts: device authorization grant only | *Import client* |
| [`client-another-agentic-web.json`](../client-another-agentic-web.json) | public, for the web: code with PKCE, DPoP-bound tokens, offline refresh token (ADR 0054) | *Import client*, then [the realm settings](web-client.md) |
| [`client-another-agentic-desktop.json`](../client-another-agentic-desktop.json) | public, for the desktop app: system browser, loopback redirect (ADR 0047) | *Import client*, if used |
| [`client-another-agentic-android.json`](../client-another-agentic-android.json) | public, Android: PKCE, DPoP, one App Link callback (ADR 0047) | *Import client*, before a mobile release |
| [`client-another-agentic-ios.json`](../client-another-agentic-ios.json) | public, iOS: PKCE, DPoP, one Universal Link callback (ADR 0047) | *Import client*, before a mobile release |

The import check: [import-check](import-check.md).
