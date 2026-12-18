# The orchestrator's configuration file: push (1 of 7)

[All parts](../push.md)

## Every key (continued)

### `push`

*Built 2026-12-12 ([ADR 0077](../../../architecture/09-architecture-decisions.md), slice N3b of [#384](https://github.com/vymalo/another-agentic-system/issues/384)).* The push devices of the people. The section is optional. **Without it no device can be registered.** The procedures of the devices then answer 404 `notifications_disabled`, and `getConfig` has no `notifications` member.

A device's address is a capability to push to that device. It is an endpoint, a token or a topic, with the Web Push keys. The orchestrator **seals it in the store that [`secrets`](../every-key-continued-2.md) names** and keeps only a keyed digest of it beside the device. The digest tells that an address is registered already. The notification store never sees an address. The section needs `secrets`. A process that serves routes (`all`, `control-plane`) builds the vault. A `worker` builds nothing for it.

The section needs the Cargo feature `push-webpush`, which is **on by default**. A build that drops it refuses the section when the file is read (exit 78) and never ignores it.
