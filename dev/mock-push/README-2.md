# The mock push service and the notification scenario, continued

Part of [The mock push service and the notification scenario](README.md).

The name `mock-push` resolves to a private address, which the egress guard of ADR 0046 refuses. `push.webPush.testOnly` and `push.webPush.testOnlyEgressAllow` in `orchestrator.yaml` let that one host through. A real deployment sets neither: the file is refused in production, and the orchestrator logs a warning while they are set. The script also checks that the guard still refuses `http`, a private address and `localhost`.

The scenario then:

1. registers two devices (A and B) for `notify@example.com`;
2. makes `mock-coder` ask a question while no stream is open. Each device must get one push with exactly `{v, id, kind, thread, count}`, and `getNotification` must say the same;
3. opens the thread's connect stream for device A, makes the agent ask again, and checks that B got a second push and A got none;
4. ends a thread and checks the `done` or `pull_request` push, once per kind.

To read the mock by hand, copy its CA out of the stack: `docker compose --profile app cp mock-push:/tls/ca.pem /tmp/mock-push-ca.pem`, then `curl --cacert /tmp/mock-push-ca.pem https://127.0.0.1:8107/__admin/deliveries`. [The push path](../../docs/api/notifications-v1/push-path.md) shows each step and where it can fail.
