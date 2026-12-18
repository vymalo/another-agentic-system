# Push devices

[Index](../reference.md).

A person's own push devices. No address is in an answer.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listMyDevices` | query | Lists the person's push devices. Never an address. | none | `MyDevices` |
| `registerDevice` | mutation | Registers a push device from a Web Push subscription and returns its id. The same address again is the same device. | `body`: `RegisterDeviceRequest` | `RegisteredDevice` |
| `deleteDevice` | mutation | Removes a push device and erases its sealed address. | `deviceId`: `String` | `NoContent` (`{}`) |
| `sendTestPush` | mutation | Sends one test push to the person's own device, now, in one try. | `deviceId`: `String` | `NoContent` (`{}`) |
