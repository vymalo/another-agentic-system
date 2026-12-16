# Push notifications (v1): the push path

This page is part of [Push notifications (v1)](../notifications-v1.md).

It follows one push from the commit of a thread's log to a device. It says which step can fail and what the row of the outbox ends as. The two diagrams are a pair: the first is the interaction, the second is the life of one `notify` row.

## The interaction

```mermaid
sequenceDiagram
    accTitle: One push, from the commit of a thread to a device
    accDescr: The application tells a notification, the dispatcher reads it and judges the device, the egress guard and the push service, and each failing edge ends the row.
    autonumber
    participant App as Application
    participant Store as Notification store
    participant Disp as Dispatcher
    participant Vault as Secret store
    participant Guard as Egress guard (ADR 0046)
    participant Push as Push service
    participant Dev as Device

    App->>Store: commit the events of the thread
    App->>Store: tell the intents of the fold, one `notify` row per device
    Disp->>Store: read the row, the notification, the device, the presence lease
    alt the notification expired or was superseded, or the level says no
        Disp-->>Store: end the row as skipped (expired or superseded)
    else the device holds the thread's connect stream open
        Disp-->>Store: end the row as skipped (quiet)
    else
        Disp->>Vault: open the sealed address
        Disp->>Guard: judge the endpoint and every address its host resolves to
        alt the guard refuses (egress refused)
            Disp-->>Store: end the row as dead (failed), nothing is sent
        else
            Disp->>Push: POST the encrypted payload with the VAPID token
            alt 201
                Push-->>Disp: 201
                Disp-->>Store: end the row as delivered
                Push->>Dev: the push
                Dev->>App: GET the notification by its id (getNotification)
            else 404 or 410
                Push-->>Disp: gone
                Disp-->>Store: drop the sealed address and the device, end the row as skipped (gone)
            else 408, 429, 5xx or no connection
                Push-->>Disp: busy
                Disp-->>Store: the row is pending again (retry)
            else any other status
                Push-->>Disp: refused
                Disp-->>Store: end the row as dead (failed)
            end
        end
    end
```

## The life of a row

```mermaid
stateDiagram-v2
    accTitle: The life of one notify row
    accDescr: A row is pending, and ends as skipped, dead or delivered; a busy push service sends it back to pending.
    [*] --> pending: a notification is told for a device
    pending --> skipped: expired, superseded or the level says no
    pending --> skipped: quiet, the device shows the thread
    pending --> skipped: gone, no sealed address
    pending --> dead: failed, egress refused
    pending --> delivered: the push service answers 201
    pending --> skipped: gone, the push service answers 404 or 410
    pending --> pending: retry, 408 or 429 or 5xx or no connection
    pending --> dead: failed, any other status
    pending --> dead: failed, the eighth try
    delivered --> [*]
    skipped --> [*]
    dead --> [*]
```

## The test-only allowance

The egress guard refuses a host that resolves to a private address. A local stack's push service is a container on the stack's own network, so its name resolves to one. The two keys of [`push.webPush`](../config/push.md) let that one host through, and nothing else:

- `testOnly: true` says the process is a development or test stack. The file is refused when `server.environment` is `production`.
- `testOnlyEgressAllow` lists exact host names. It is refused unless `testOnly` is also `true`, and refused in production. The orchestrator logs a warning at startup while it is set.

The guard is as strict as before for every other host. It still wants `https`. It still refuses every other private, loopback and link-local address, at the registration of a device and again at the connection. The allowance takes no address and no `*.` entry.

## The end-to-end scenario

[`dev/notify-e2e.sh`](../../../dev/notify-e2e.sh) runs this path on the local stack ([the mock push service](../../../dev/mock-push/README.md)). It checks four things. A thread that waits pushes `needs_you` to each device with exactly `{v, id, kind, thread, count}`. `getNotification` answers the same. A device that shows the thread gets no push while the person's other device does. A thread that ends pushes `done` or `pull_request`, once per kind.
