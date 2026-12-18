# Push notifications (v1): presence

Part of [Push notifications (v1)](../notifications-v1.md).

A client that shows a thread opens `GET /agui/threads/{id}/connect` with `X-Vymalo-Device: <device id>`. While the stream is open, that device gets no push for that thread. The person's other devices still do: each is judged alone. A device id that is not the caller's is ignored.

The lease lives in the notification store, so stream and dispatcher may be on different replicas. The web closes its stream after the page is hidden for 30 s and catches up on return with the [history](../history.md) read.

The web calls the stream as `connectThread`, whose optional argument `deviceId` [`orch-rpc`](../../../orchestrator/crates/rpc/README.md) sends as that header (as `lastEventId` is `Last-Event-ID`). `server.cors` allows it.
