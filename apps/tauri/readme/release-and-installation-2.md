# Release and installation, continued

Part of [Release and installation](release-and-installation.md).

Conventional Commits on `main` are collected by `.github/workflows/release-please.yml`. It uses the narrowly scoped GitHub App
secrets `RELEASE_PLEASE_APP_CLIENT_ID` and `RELEASE_PLEASE_APP_PRIVATE_KEY` so it can create or update one release PR; its merge
creates `vX.Y.Z`. The app must be installed on this repository with only **Contents: read and write** and **Pull requests: read and
write**. Set the repository variable `RELEASE_PLEASE_APP_SLUG` to the app slug: desktop and mobile delivery accept a published release
only when its author is that app's bot. The default `GITHUB_TOKEN` is intentionally not used, because tags it creates do not start the asset workflow.

Continued: [release-and-installation-2](release-and-installation-2.md).
