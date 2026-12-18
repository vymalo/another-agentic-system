# Store setup and secrets, continued

Part of [Store setup and secrets](store-setup-and-secrets.md).

The iOS release uses `macos-26` and checks that Xcode and the iOS SDK are version
26 or newer. Apple's minimum App Store Connect upload requirement is
Xcode 26 with the iOS 26 SDK (*verified 2026-10-11*,
[Apple SDK requirements](https://developer.apple.com/news/upcoming-requirements/?id=04282026a)).

Every release-published run requires a strict `vX.Y.Z` tag. Release-please's
GitHub App is the publisher used by this repository: its bot login must match the
`RELEASE_PLEASE_APP_SLUG` repository variable. Protect release/tag creation
accordingly. The workflow then always submits the signed Android bundle to Play
internal testing and the signed iOS IPA to TestFlight.

The Android and iOS app builds set `AGENTIC_SIGN_IN=claimed` and use their own
public clients (`another-agentic-android` and `another-agentic-ios`). Desktop
builds retain loopback sign-in.

