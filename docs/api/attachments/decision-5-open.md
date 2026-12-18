# Attachments: open item 5, whether an agent opts in

Part of [attachments (v1)](../attachments.md).

**Open, to settle before the pull request that sends a file.** Does the orchestrator read a card's input modes to decide whether to send a file, and does the pinned adam fetch a URL part?

Read on 2026-11-28:

- The orchestrator reads no card's `defaultInputModes` and no skill's `inputModes`.
- Adam at the pinned `9f90f1e` does not fetch a URL part. Both inbound functions (`adam-a2a-runtime/src/files_in.rs`, `convert.rs`, `vymalo.rs`) turn it into the line `[linked: <url>]` in the message text. They remove control characters and cut the URL at 512 characters.
- Only a `raw` part of PNG, JPEG, GIF or WebP bytes is read as an image. So `image/*` on a URL part gives the model no image.
- Adam's card says `defaultInputModes: ["text/plain"]`.

**Not checked:** the running image (only source was read). Whether an agent tool would fetch a link from the text. How long a deployment's signed link is, and so whether the cut breaks it. Any agent other than adam.

So a signed link sent to the pinned adam would sit in the text its model reads. That is also a way for the URL to come back. The rule that the log keeps no URL covers what the orchestrator writes. Nothing stops an agent from quoting a link in its reply.
