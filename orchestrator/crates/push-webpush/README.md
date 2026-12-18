# orch-push-webpush

`PushSender` over Web Push: the request of RFC 8030, the encryption of RFC 8291 and the identification of RFC 8292. It serves two channels with one wire: `Channel::WebPush` (a browser's push service) and `Channel::UnifiedPush` (a distributor's endpoint).

An adapter of the `PushSender` port in [`orch-ports`](../ports/README.md) ([ADR 0077](../../../docs/architecture/09-architecture-decisions.md)). The contract is [`notifications-v1.md`](../../../docs/api/notifications-v1.md). The [binary](../../bin/orchestrator/README.md) has the feature `push-webpush`, on by default, and builds a `WebPushSender` when the `push` section is set. The dispatcher and the test push send through it.

- [API at a glance](docs/api.md)
- [Choices and dependencies](docs/choices.md)
- [Tests and what is verified](docs/tests.md)
