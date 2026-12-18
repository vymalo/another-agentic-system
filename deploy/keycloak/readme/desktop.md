# The desktop client `another-agentic-desktop` (ADR 0047)

Part of the [Keycloak README](../README.md). The desktop app ([`apps/tauri`](../../../apps/tauri/README.md)) is the web's page in a window, so its client is the web's with two differences (ADR 0047, amendment 2026-10-09):

- *Valid redirect URIs* is **`http://127.0.0.1/callback`**: the app opens the browser and listens on a loopback port the system gives it. Keycloak matches a `127.0.0.1` redirect on any port ([RFC 8252, 7.3](https://www.rfc-editor.org/rfc/rfc8252#section-7.3)), and refuses `localhost` or another path (*verified 2026-10-09*, `cargo xtask ci keycloak-import-check`).
- *Web origins* are the webview's own: `tauri://localhost` (macOS, Linux), `http://tauri.localhost` (Windows, Android), `https://tauri.localhost`, so the page can call the token and revocation endpoints (*verified 2026-10-09*). There is no post-logout redirect URI: signing out opens Keycloak's page in the browser and stays there.

Import it when the desktop app is used. The realm settings of the web client (`offline_access`, *Revoke Refresh Token*) hold for it. The API must let the webview's origins call it: `orchestrator.cors.allowedOrigins` ([calls from the apps](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#calls-from-the-desktop-and-mobile-apps)).
