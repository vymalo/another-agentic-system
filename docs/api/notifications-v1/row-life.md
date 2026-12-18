# Push notifications: the life of a row

Part of [push notifications (v1)](../notifications-v1.md), [the push path](push-path.md).

```mermaid
stateDiagram-v2
    accTitle: The life of one notify row
    [*] --> pending: a notification is told for a device
    pending --> skipped: expired, superseded, level says no, quiet, gone
    pending --> dead: egress refused, other status, eighth try
    pending --> delivered: 201
    pending --> pending: retry (408, 429, 5xx, no connection)
    delivered --> [*]
    skipped --> [*]
    dead --> [*]
```

`skipped` also covers a push service that answers `404` or `410` (the sealed address and the device are dropped) and a device with no sealed address.
