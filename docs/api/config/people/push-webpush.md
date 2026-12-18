# Every key: push web push

| Key | Type, default |
|---|---|
| `push.webPush.vapidPrivateKey` | **secret**: the 32 octets of a P-256 private scalar as base64url without padding, as `npx web-push generate-vapid-keys` prints it. The public half is derived and served to the web. Changing it makes every browser subscription refuse the next push, so the web subscribes again |
| `push.webPush.subject` | the contact of RFC 8292 section 2.1: a `mailto:` or `https:` URI of at most 256 characters, no control character or double quote |
| `push.webPush.testOnly` | `false`. **Development or test stacks only.** Says this process is one, so `testOnlyEgressAllow` is read. **Refused when `server.environment` is `production`**; a warning at startup while set |
| `push.webPush.testOnlyEgressAllow` | none. **Development or test only.** Exact lower-case host names (`mock-push`: no address, `*.` entry or port), at most 8, that the egress guard of [ADR 0046](../../../architecture/09-architecture-decisions.md) lets a push endpoint name even when they resolve to a private address. **Refused unless `testOnly` is `true`**, and in production. Every other host is judged as before |
