# Store setup and secrets

Part of [Mobile release](../MOBILE.md).

The release GitHub App must be installed on this repository with **Contents:
read and write**. Its `RELEASE_PLEASE_APP_CLIENT_ID` and
`RELEASE_PLEASE_APP_PRIVATE_KEY` secrets upload the completed AAB and IPA to the
GitHub Release which release-please already opened.

Android requires these repository secrets, except for the alias:

- `ANDROID_KEYSTORE_BASE64`: base64 of the private upload `.jks` file.
- `ANDROID_KEYSTORE_PASSWORD` and `ANDROID_KEY_PASSWORD`: the two keystore
  passwords.
- `ANDROID_KEY_ALIAS`: the key alias (a repository variable, not a secret).
- `GOOGLE_PLAY_SERVICE_ACCOUNT_JSON_BASE64`: a base64 Google Play service
  account key with permission to release to the internal track.

The bundle ID and Play package are `com.vymalo.agentic`. Create the Play Console
app and grant that service account internal-track access before the first
automated upload.

Continued: [store-setup-and-secrets-2](store-setup-and-secrets-2.md).
