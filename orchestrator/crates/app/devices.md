# orch-app: push devices and notifications

ADR 0077, slices N3b to N3d. Rest of the crate: [README](README.md).

`AppConfig.devices` (`DeviceSettings`) holds what push needs: the object-safe `AddressVault` (every `SecretStore` is one, as `SealedByStore`), the key of the address digests, and what the web is told (`NotificationsPublic`). `DeviceSettings::with_delivery` gives the dispatcher the sender (`PushDelivery`; every `PushSender` is one, as `Delivering`).

- `App::register_device`, `my_devices` and `remove_device` need `thread.read`.
- A registration judges the endpoint with the egress guard and makes the keyed digest (`address_digest`), writes the device row, then seals the address under `device:<id>`. If the seal fails, the row is taken back.
- A removal erases the sealed address first; erasing an account erases sealed addresses before rows. The notification store never sees an address.
- A refusal is `AppError::Device` (`DeviceRefusal`). Tests: `tests/devices.rs`, `tests/account.rs`.

More: [telling and presence](notify.md), [settings and the test push](notification-settings.md).
