# Local builds

Part of [Mobile release](../MOBILE.md).

Install Android Studio (SDK, NDK, and JDK) for Android, or Xcode 26 or newer for
iOS. Run these from the repository root:

```sh
cd apps/tauri
pnpm install
AGENTIC_SIGN_IN=claimed AGENTIC_CLIENT_ID=another-agentic-android pnpm build:web
pnpm tauri android build --aab --target aarch64 --config src-tauri/tauri.deployment.json

# Rebuild the web for the iOS public client before building that target.
AGENTIC_SIGN_IN=claimed AGENTIC_CLIENT_ID=another-agentic-ios pnpm build:web
APPLE_DEVELOPMENT_TEAM=YOURTEAMID pnpm tauri ios build --export-method app-store-connect --config src-tauri/tauri.deployment.json
```

Android release signing reads the ignored
`src-tauri/gen/android/keystore.properties`; the CI workflow writes it from
secrets. Do not commit that file or a keystore. iOS release signing requires an
Apple Developer account and either Xcode automatic signing or the equivalent
manual signing credentials.

`build:web` writes the claimed-link sign-in mode, platform-specific client ID,
and the deployment CSP overlay. Its API and issuer origins come from
`deployment.json` unless `AGENTIC_API_ORIGIN` and `AGENTIC_ISSUER_ORIGIN` override
them. Do not reuse a desktop web export for a mobile build: its default loopback
callback cannot return authorization to the mobile app. The issuer must have the
matching public client and exact HTTPS callback configured, and the deployment
must serve matching App Links / Universal Links association documents.

