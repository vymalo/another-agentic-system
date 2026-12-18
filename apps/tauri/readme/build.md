# Build

Part of [Desktop app](../README.md).

```sh
sudo apt-get install libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev libssl-dev   # Linux, once (Tauri's prerequisites)
cd apps/tauri
pnpm install
pnpm build:debug        # the web for the app, then a debug .deb: src-tauri/target/debug/bundle/deb/
pnpm build              # release .deb and AppImage (what CI keeps: .github/workflows/desktop.yml)
pnpm check:release      # structural checks for the release-please and release workflows
cd src-tauri && cargo test --locked
```

For another deployment, edit `deployment.json`, or: `AGENTIC_API_ORIGIN=https://chat.example.com AGENTIC_ISSUER_ORIGIN=https://id.example.com pnpm build`.
Build with `pnpm build` (or `build:debug`): a bare `tauri build` has no `connect-src` for the API.

