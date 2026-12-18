# Push notifications (v1): where an address lives

Part of [Push notifications (v1)](../notifications-v1.md).

The application seals the address in the secret store under `device:<id>`. The notification store keeps only a keyed digest of `(person, channel, address)`, to tell that an address is registered, and never sees an address.

- A registration writes the device first and seals second. A device with no sealed address is one the dispatcher drops.
- A removal erases the sealed address first.
- Erasing an account erases its devices' sealed addresses, then the rows.

## Endpoints

An endpoint must be `https` and pass the egress guard of [ADR 0046](../../architecture/09-architecture-decisions.md) (no private address), else `422 invalid_endpoint`. Only a dev or test stack may allow a named host ([`push`](../config/people/push.md): `testOnly`).
