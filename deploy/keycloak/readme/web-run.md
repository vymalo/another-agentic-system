# The web client's run

Part of the [Keycloak README](../README.md), after [what was verified](web-proof.md).

**Run 2026-10-09** against Keycloak 26.6.1 in a container. It used a realm made from these files, the orchestrator and the web's production build in Chromium (steps in the ADR 0054 amendment). These behaved as written: sign-in, DPoP on every call, a refresh with a proof and an offline session. So did *Revoke Refresh Token* (rotation, two tabs, one refresh). So did a revoked refresh token (banner, no second attempt, popup) and sign-out (offline session revoked). Keycloak's discovery answers any origin. Its token and revocation endpoints let the page send the `DPoP` header to the client's *Web origins* (`Cors.DEFAULT_ALLOW_HEADERS` of 26.6.1, *verified 2026-10-09*). *Unverified:* the console labels.
