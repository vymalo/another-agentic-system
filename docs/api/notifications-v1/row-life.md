# Push notifications: the life of a row

Part of [push notifications (v1)](../notifications-v1.md), [the push path](push-path.md).

![The life of one notify row](row-life-states-1.svg)

`skipped` also covers a device with no sealed address. It covers a `404` or `410` too, which drops the address and the device.
