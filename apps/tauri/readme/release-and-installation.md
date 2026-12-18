# Release and installation

Part of [Desktop app](../README.md).

```mermaid
sequenceDiagram
  participant Main
  participant ReleasePlease
  participant Owner
  participant Delivery
  participant Tap
  Main->>ReleasePlease: Conventional Commits
  ReleasePlease->>Owner: Create or update release PR
  Owner->>Main: Merge release PR
  ReleasePlease->>Delivery: Publish versioned release
  Delivery->>Delivery: Build (macOS: sign, notarize, verify), attach, install on four architectures
  Delivery->>Tap: Create or update one upgrade PR
```

```mermaid
stateDiagram-v2
  [*] --> ReleasePR
  ReleasePR --> Published: Owner merges
  Published --> AssetsAttached: Bundles succeed
  AssetsAttached --> InstallVerified: Four Homebrew installs succeed
  InstallVerified --> TapPR: Newer or changed version
  InstallVerified --> NoChange: Already merged or stale version
  AssetsAttached --> Failed: Installation fails
  TapPR --> [*]
  NoChange --> [*]
```

Continued: [release-and-installation-2](release-and-installation-2.md).
