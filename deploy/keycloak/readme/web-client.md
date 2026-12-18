# The web client `another-agentic-web` (ADR 0054)

Part of the [Keycloak README](../README.md). ADR 0054 makes the web a public OAuth client: it signs in at Keycloak itself, keeps its tokens in IndexedDB bound to a key the browser cannot export, and uses an **offline** refresh token (once, by one tab) to stay signed in. Nothing here is used until the chart's `auth.browser.enabled` is on; importing the client changes nothing for people signing in through oauth2-proxy today.

The client export sets: **public** (no secret), *Standard flow* only (*Direct access grants*, *Implicit*, *Service accounts* off), PKCE `S256`, ***Require DPoP bound tokens* on** (`dpop.bound.access.tokens`), redirect URI `https://agentic.servers.segning.pro/auth/callback`, Web origins `https://agentic.servers.segning.pro` (CORS for the token endpoint), post-logout `https://agentic.servers.segning.pro/*`, *Access Token Lifespan* **5 minutes**, and `offline_access` among the *optional* scopes.

The two mappers are those of `another-agentic`, with one difference: **the audience goes into the access token only**. The ID token is not bound to the browser's key, and the orchestrator would take one with `another-agentic` in `aud` as a plain `Bearer` (*verified 2026-10-09* against Keycloak 26.6.1: `200` before, `401` after; ADR 0054 amendment).

Steps to do, in order: [the web client's steps](web-steps.md).
