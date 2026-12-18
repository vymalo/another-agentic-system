# Not yet

Part of [Desktop app](../README.md).

- **Signed macOS delivery and updater**: the earlier Homebrew checks proved installation,
  not Gatekeeper acceptance, app launch, or authentication. Developer ID signing,
  notarization and verification are now required by release automation, but a live
  signed release and its downloaded app's launch remain *unverified*. Historical
  unsigned releases are not repaired. There is no updater.
- **Linux runtime**: AppImages need compatible system libraries and FUSE; installation checks do not prove GUI startup.
  See the [AppImage FUSE troubleshooting guide](https://docs.appimage.org/user-guide/troubleshooting/fuse.html), including
  `--appimage-extract-and-run` for systems without FUSE.
- **Mobile device and store proof**: Android and iOS use claimed HTTPS callbacks, their distinct public clients, and the association
  documents described in `MOBILE.md`; their release workflow submits only after a published release-please `vX.Y.Z` release exists.
  Real App Links/Universal Links validation on devices, streaming `fetch` in mobile webviews, and signed delivery to the live stores
  remain *unverified*.
- **Choosing the deployment** at the first start: the API's origin is fixed when the app is built.
