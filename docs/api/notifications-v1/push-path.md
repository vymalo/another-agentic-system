# Push notifications: the push path

Part of [push notifications (v1)](../notifications-v1.md).

One push, from the commit of a thread's log to a device. Each failing edge ends the `notify` row; see [the life of a row](row-life.md).

```mermaid
sequenceDiagram
    accTitle: One push, from the commit of a thread to a device
    participant App as Application
    participant Store
    participant Disp as Dispatcher
    participant Guard as Egress guard (ADR 0046)
    participant Push as Push service
    App->>Store: commit events, one `notify` row per device
    Disp->>Store: read row, notification, device, presence lease
    alt expired, superseded, or level says no
        Disp-->>Store: skipped
    else device holds the connect stream open
        Disp-->>Store: skipped (quiet)
    else
        Disp->>Guard: judge endpoint and every address it resolves to
        alt refused
            Disp-->>Store: dead (nothing sent)
        else
            Disp->>Push: POST encrypted payload, VAPID token
            alt 201
                Disp-->>Store: delivered
                Push-->>App: device GETs getNotification by id
            else 404 or 410
                Disp-->>Store: drop address and device, skipped (gone)
            else 408, 429, 5xx, no connection
                Disp-->>Store: pending again (retry)
            else other status
                Disp-->>Store: dead
            end
        end
    end
```
