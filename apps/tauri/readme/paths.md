# Paths of the desktop app

Part of [Desktop app](../README.md).

| Path | What |
|---|---|
| `deployment.json` | the deployment the app is built for, in one place: `apiOrigin` (`https://agentic.servers.segning.pro`) and `issuerOrigin` (`https://auth.verif.fyi`); `AGENTIC_API_ORIGIN` and `AGENTIC_ISSUER_ORIGIN` override them |
| `scripts/build-web.mjs` | builds the web's export into `web/out-tauri`, writes its `config.json` (`apiOrigin`, `clientId`: `AGENTIC_CLIENT_ID`, default `another-agentic-desktop`; `signIn`: `AGENTIC_SIGN_IN`, default `loopback`). Desktop uses loopback; Android and iOS set `claimed` with `another-agentic-android` and `another-agentic-ios`. It also writes the policy's `connect-src` for those two origins (`src-tauri/tauri.deployment.json`, passed to `tauri build --config`) |
| `src-tauri/build.rs` | the issuer's origin from the same file (or variable), compiled in: the one address the app opens in the browser |
| `src-tauri/tauri.conf.json` | the window, the bundle, and the content security policy without a remote origin (the build adds the two) |
| `src-tauri/src/assets.rs` | `/threads/<id>` and `/s/<token>` answered with their shells, as the web image's Caddy does (Tauri would fall back to `index.html`) |
| `src-tauri/src/loopback.rs` | the sign-in's listener on `127.0.0.1` and the system browser (below) |
| `src-tauri/icons/` | made from `web/public/brand/icon-512.png` with `pnpm tauri icon` |
