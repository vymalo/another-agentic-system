# Tests, continued

Part of [Tests](tests.md).

**The app against the web's mock**, by hand (run 2026-10-09 on Linux under Xvfb, with `curl` as the browser): the mock is the issuer and the API
(`web/README.md`, the mock's browser mode) with the loopback redirect and the webview's CORS switched on, and the app is built for it:

```sh
cd web && MOCK_BROWSER_AUTH=1 MOCK_LOOPBACK=1 MOCK_PUBLIC_ORIGINS=tauri://localhost,http://127.0.0.1:4010 \
  MOCK_CORS_ORIGINS=tauri://localhost pnpm mock &
cd apps/tauri && AGENTIC_API_ORIGIN=http://127.0.0.1:4010 AGENTIC_ISSUER_ORIGIN=http://127.0.0.1:4010 AGENTIC_CLIENT_ID=another-agentic-web \
  sh -c 'pnpm build:web && pnpm tauri build --debug --no-bundle --config src-tauri/tauri.deployment.json'
src-tauri/target/debug/another-agentic
```

The app shows the sign-in screen; **Sign in** opens the browser at the mock's authorization endpoint, which sends it back to the app's listener;
the app then shows the chat, and `GET /__mock/issuer?session=default` counts one code grant and the API's requests, none refused. With a browser
that never comes back, the screen says to finish in the browser and **Cancel** brings it back with no error (run again 2026-10-09 with these commands).

