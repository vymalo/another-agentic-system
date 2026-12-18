# The web client's run

Part of the [Keycloak README](../README.md), after [what was verified](web-proof.md).

**Run 2026-10-09** against Keycloak 26.6.1 in a container, the realm made from these files, the orchestrator and the web's production build in Chromium (steps in the ADR 0054 amendment): sign-in, DPoP on every call, a refresh with a proof, an offline session, *Revoke Refresh Token* (rotation, two tabs, one refresh), a revoked refresh token (banner, no second attempt, popup) and sign-out (offline session revoked) behaved as written. Keycloak's discovery answers any origin, and its token and revocation endpoints let the page send the `DPoP` header to the client's *Web origins* (`Cors.DEFAULT_ALLOW_HEADERS` of 26.6.1, *verified 2026-10-09*). *Unverified:* the console labels.
