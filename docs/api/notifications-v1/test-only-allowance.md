# Push notifications: the test-only allowance

Part of [push notifications (v1)](../notifications-v1.md).

The egress guard refuses a host that resolves to a private address. A local stack's push service is a container on the stack's network, so its name does. The two keys of [`push.webPush`](../config/people/push.md) let that one host through:

- `testOnly: true` says this is a development or test stack. The file is refused when `server.environment` is `production`.
- `testOnlyEgressAllow` lists exact host names. It is refused unless `testOnly` is `true`, and in production. The orchestrator logs a warning at startup while it is set.

Everything else stays strict: `https` is required, and every other private, loopback and link-local address is refused at device registration and again at connection. The allowance takes no address and no `*.` entry.

## The end-to-end scenario

[`dev/notify-e2e.sh`](../../../dev/notify-e2e.sh) runs the path on the local stack ([mock push service](../../../dev/mock-push/README.md)). It checks that:

- a thread that waits pushes `needs_you` to each device with exactly `{v, id, kind, thread, count}`, and `getNotification` answers the same;
- a device that shows the thread gets no push while the person's other device does;
- a thread that ends pushes `done` or `pull_request`, once per kind.
