# What each setting is for

Part of the [Keycloak README](../README.md).

1. **Client `another-agentic`**: OpenID Connect, *Client authentication* **on**, *Standard flow* on, *Direct access grants* **off**, *Implicit* off, PKCE `S256` (oauth2-proxy sends `--code-challenge-method=S256`). Redirect URI `https://agentic.servers.segning.pro/oauth2/callback`, Web origins `https://agentic.servers.segning.pro`, post-logout `https://agentic.servers.segning.pro/*`. *Access Token Lifespan* **15 minutes** (client override): oauth2-proxy refreshes every `oauth2Proxy.cookieRefresh` (10 minutes), which must be shorter. The orchestrator ends a stream at the token's `exp` plus 60 seconds and the web reconnects (ADR 0033), so 15 minutes is invisible. *Unverified:* the realm's default lifespan (5 minutes from memory) and that `keycloak-oidc` refresh re-issues an ID token oauth2-proxy forwards. **Credentials → Client secret** is `oauth2_client_secret`.

Next: [client roles](settings-roles.md).
