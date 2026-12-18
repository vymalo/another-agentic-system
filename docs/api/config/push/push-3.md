# The orchestrator's configuration file: push (3 of 7)

[All parts](../push.md)

| Key | Type, default | When |
|---|---|---|
| `push.webPush.testOnlyEgressAllow` | none. **For a development or test stack only.** Exact lower-case host names (`mock-push`: no address, no `*.` entry, no port), at most 8, that the egress guard of [ADR 0046](../../../architecture/09-architecture-decisions.md) lets a push endpoint name even when they resolve to a private address. **Refused unless `testOnly` is `true`**, and refused in production. Every other host is judged as before, at the registration of a device and at the connection | now |

The two test-only keys exist for [`dev/notify-e2e.sh`](../../../../dev/notify-e2e.sh), whose push service is a container on the stack's own network. A deployment that serves people sets neither. [The push path](../../notifications-v1/push-path.md) shows where the guard stands.

`push.addressKey` and `push.webPush.vapidPrivateKey` are two more of the secrets of the contract, which `the_secrets_are_the_thirty_the_contract_names` in `crates/config/tests/schema.rs` lists. A secret that does not resolve stops the process at startup. So does one that is not a key. The error names the key and never its text. Changing the VAPID key makes every browser subscription refuse the next push, so the web subscribes again.
