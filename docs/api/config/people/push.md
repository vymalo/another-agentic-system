# Every key: push

*Built 2026-12-12* ([ADR 0077](../../../architecture/09-architecture-decisions.md)). The push devices of the people. Optional: **without it no device can be registered**, the device procedures answer 404 `notifications_disabled` and `getConfig` has no `notifications` member. A device's address (an endpoint, token or topic, with the Web Push keys) is a capability to push to it. The orchestrator **seals it in the store [`secrets`](../artifacts-and-secrets/secrets.md) names**. It keeps beside the device only a keyed digest, which tells that an address is registered. The notification store never sees an address. The section needs `secrets` and the Cargo feature `push-webpush` (on by default; a build without it refuses the section, exit 78). A process that serves routes builds the vault. A `worker` builds nothing for it.

| Key | Type, default |
|---|---|
| `push.addressKey` | **secret**, at least 32 bytes: the HMAC-SHA-256 key of an address digest. Not another purpose's key (`threadTools.secret`, `sharing.secret`, `person.subjectKey` are refused). **Changing it makes every registered device new**: people register again |
| `push.webPush` | the Web Push channel (RFC 8030, 8291, 8292), for browsers and UnifiedPush distributors. The only channel today, so required |
