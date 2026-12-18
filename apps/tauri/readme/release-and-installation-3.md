# Release and installation, continued

Part of [Release and installation](release-and-installation.md).

Base64 only the two files, not passwords or IDs. On macOS, use
`base64 -i /path/to/file.p12 | pbcopy` (and the same command for the `.p8` file),
then paste into the appropriate GitHub secret. Base64 is encoding, not
encryption; never commit the files or paste their contents in an issue or chat.
Find the identity with `security find-identity -v -p codesigning`.

The release path requires these values and fails instead of publishing unsigned
macOS assets when signing or notarization fails. It verifies the bundle signature
and notarization ticket before uploading. Local development builds remain
unsigned by default. macOS signing and API-key notarization requirements are
*verified 2026-10-12* against [Tauri's macOS signing guide](https://v2.tauri.app/distribute/sign/macos/).
The same ASC key is used for iOS automatic signing and TestFlight; see
[Mobile release](../MOBILE.md#store-setup-and-secrets) for its permissions and App ID.

The version is one release-please source of truth: `.release-please-manifest.json`, `apps/tauri/package.json`,
`apps/tauri/src-tauri/tauri.conf.json`, and the annotated Cargo package version. The initial manifest was seeded at `0.1.0`;
release-please advances it with each release. A deliberate version override uses a Conventional Commit footer such as
`Release-As: X.Y.Z`, not a reset of the manifest to an old version.

