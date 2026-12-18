# The orchestrator's configuration file: push (2 of 7)

[All parts](../push.md)

| Key | Type, default | When |
|---|---|---|
| `push.addressKey` | **secret**. The key the digest of a device's address is made with (HMAC-SHA-256), at least 32 bytes. It is not the key of another purpose: `threadTools.secret`, `sharing.secret` and `person.subjectKey` are refused here. **Changing it makes every registered device new**, so the people register their devices again | now |
| `push.webPush` | The Web Push channel (RFC 8030, 8291, 8292). It serves the browsers and the UnifiedPush distributors. The only channel today, and so required | now |
| `push.webPush.vapidPrivateKey` | **secret**. The VAPID private key: the 32 octets of a P-256 private scalar as base64url without padding, as `npx web-push generate-vapid-keys` prints it. The public half is derived from it and served to the web | now |
| `push.webPush.subject` | The contact of RFC 8292 section 2.1: a `mailto:` or an `https:` URI of at most 256 characters, none a control character or a double quote | now |
| `push.webPush.testOnly` | `false`. **For a development or test stack only.** Says that this process is one, so that `testOnlyEgressAllow` is read. **Refused when `server.environment` is `production`.** The process logs a warning at startup while it is set | now |
