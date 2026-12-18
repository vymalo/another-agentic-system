# What the deployment needs

Part of [Desktop app](../README.md).

1. The Keycloak client [`deploy/keycloak/client-another-agentic-desktop.json`](../../../deploy/keycloak/client-another-agentic-desktop.json): public, PKCE S256,
   DPoP-bound tokens, the redirect `http://127.0.0.1/callback` (Keycloak matches it with any port: RFC 8252 section 7.3) and the web origins
   `tauri://localhost`, `http://tauri.localhost` and `https://tauri.localhost` (what lets the page call the token endpoint).
2. The chart in browser mode, with `orchestrator.cors.allowedOrigins: [tauri://localhost, http://tauri.localhost]`
   ([`deploy/chart/README.md`, "Calls from the desktop and mobile apps"](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#calls-from-the-desktop-and-mobile-apps)), and an orchestrator image
   that has `server.cors`.

