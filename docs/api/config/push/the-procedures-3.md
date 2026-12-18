# The orchestrator's configuration file: push (7 of 7)

[All parts](../push.md)

`getConfig` gains `notifications: {channels, vapidPublicKey}` when the section is set. The web gives `vapidPublicKey` to `PushManager.subscribe` as the `applicationServerKey`.
