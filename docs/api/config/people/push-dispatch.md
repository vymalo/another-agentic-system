# push: the dispatcher and an example

The two test-only keys exist for [`dev/notify-e2e.sh`](../../../../dev/notify-e2e.sh), whose push service is a container on the stack's own network. A deployment that serves people sets neither ([the push path](../../notifications-v1/push-path.md)). `push.addressKey` and `push.webPush.vapidPrivateKey` are among the contract's secrets. A secret that does not resolve, or is not a key, stops the process at startup (the error names the key, never its text).

**The dispatcher that sends** (slice N3c) runs in a process that runs workers (`all`, `worker`). That process builds the same vault and Web Push sender from `push.webPush`. A `worker` therefore needs `push`, `secrets` and its keys as well. A worker without `push` finishes a `notify` row as skipped and sends nothing. No new key. Not built: the ntfy and APNs channels (`push.ntfy`, `push.apns`).

```yaml
secrets:
  store: pg
  pg:
    keys: [{ id: k1, key: { file: /run/secrets/user-secrets-key } }]
    current: k1
push:
  addressKey: { file: /run/secrets/push-address-key }
  webPush:
    vapidPrivateKey: { file: /run/secrets/push-vapid-key }
    subject: mailto:operator@example.com
```

`getConfig` gains `notifications: {channels, vapidPublicKey}` when the section is set; the web gives `vapidPublicKey` to `PushManager.subscribe` as the `applicationServerKey`.
