# What the web client does not do, and what was verified

Part of the [Keycloak README](../README.md), after [the steps](web-steps.md).

**Not done.** Signing out of Keycloak elsewhere does **not** end an offline token; the person's account console (*Applications*) or an administrator (*Users → Consents*, *Sessions → Offline*) does. A script in the page can use the session while it is open (DPoP stops theft of a usable token, not a live takeover): the web's content security policy and the 5-minute token bound that (ADR 0054, *Consequences*).

**Verified 2026-10-07** against the ADR's sources: Keycloak 26.6.1 has DPoP (RFC 9449) GA and on by default; a public client with *Require DPoP bound tokens* gets an access token **and a refresh token, offline included, bound to its key** (a refresh without a proof, or with another key's, is `invalid_grant`); Keycloak has **no `DPoP-Nonce`** at its token endpoint and bounds a proof's `iat` to 10 s plus 15 s skew with a single-use `jti`; `offline_access` is allowed for a public client with PKCE; *Revoke Refresh Token* applies to offline tokens.

The run: [web run](web-run.md).
