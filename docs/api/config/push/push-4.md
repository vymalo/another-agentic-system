# The orchestrator's configuration file: push (4 of 7)

[All parts](../push.md)

**The dispatcher that sends** (slice N3c) is built. It runs in a process that runs workers (`all`, `worker`), which builds the same vault and the Web Push sender from `push.webPush`. A process that serves routes (`all`, `control-plane`) builds it for the devices and the presence of the streams. A `worker` therefore needs the `push` section, `secrets` and its keys as well. A worker without `push` finishes a `notify` row as skipped and sends nothing. There is no new key.

Not built yet: the ntfy and APNs channels (`push.ntfy`, `push.apns`).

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
