# The mobile clients (ADR 0047)

Part of the [Keycloak README](../README.md). Import `another-agentic-android` and `another-agentic-ios` before a mobile release. They are separate public clients, so one platform cannot broaden the other's redirect or web-origin allow-list. Both use code with `S256` PKCE, required DPoP-bound tokens, a five-minute access token, optional `offline_access`, the `another-agentic` access-token audience and the `agentic_roles` mapper. Each accepts exactly one redirect URI, an app-claimed HTTPS URL (no custom scheme, not the web's `/auth/callback`):

```text
https://agentic.servers.segning.pro/mobile/auth/callback
```

Android's only Web Origin is `http://tauri.localhost`, and iOS's is `tauri://localhost`. They let each webview call the token and revocation endpoints with its `DPoP` header. The chart requires the identical pair in `orchestrator.cors.allowedOrigins` whenever it serves the association documents. An app then cannot sign in and be refused by CORS.

The clients alone do not claim the link. Before deployment set the real `mobileAppLinks.android.sha256CertFingerprints` and `mobileAppLinks.ios.appId` in home-os; the chart then serves `/.well-known/assetlinks.json` and `/.well-known/apple-app-site-association` on the same host. It refuses to render without the Android fingerprint(s), the Apple Team ID plus bundle ID, browser DPoP mode and both CORS origins. The test identities in the chart are non-deployable: never copy them into home-os.
