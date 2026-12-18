# Store setup and secrets, continued

Part of [Store setup and secrets](store-setup-and-secrets.md).

For App Links, configure `mobileAppLinks.android.sha256CertFingerprints` in the
deployment chart with the **app-signing** certificate from Play Console, not the
upload-key certificate: Google Play signs the package delivered to devices.
For a directly installed local build, its signing certificate must also be listed
if its callback should open the app. The chart validates the fingerprint format,
not ownership or a match to the delivered app.
This distinction is *verified 2026-10-11* against
[Android's association-file requirements](https://developer.android.com/training/app-links/configure-assetlinks).

iOS uses the same bundle identifier as macOS: `com.vymalo.agentic`. Its Apple
App ID / Universal Links association value is `YOURTEAMID.com.vymalo.agentic`,
where `YOURTEAMID` is your ten-character Team ID. That is not the numeric Apple
ID assigned to the app in App Store Connect.

iOS requires:

- `ASC_KEY_ID`, `ASC_ISSUER_ID`, and `ASC_API_KEY_BASE64`: an App Store Connect
  API key ID and issuer ID in plain text, and the base64 `.p8` private key.
- `APPLE_DEVELOPMENT_TEAM`: the ten-character Apple Developer Team ID (a
  repository variable, not a secret). Use this same Team ID in the deployment's
  `mobileAppLinks.ios.appId`, followed by `.com.vymalo.agentic`.

Continued: [store-setup-and-secrets-2](store-setup-and-secrets-2.md).
