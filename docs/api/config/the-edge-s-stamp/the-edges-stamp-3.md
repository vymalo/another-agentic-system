# The orchestrator's configuration file: The edge's stamp (3 of 4)

[All parts](../the-edge-s-stamp.md)

- **The client of a thread and of a job.** The orchestrator records the kind (`x-edge-kind`) and the device (`x-edge-device`)
  of a stamped request. The thread keeps the client of the request that created it. Each job keeps the client of the
  message that started it. The kind is `phone`, `desktop`, `web` or `agent`; the orchestrator records any other word as
  absent, never as the text that came. The kind goes on the `user_message` and on the job's usage events (`clientKind`).
  It also goes into the usage ledger, `getMyUsage`'s `clients`, `Thread.clientKind` and the request's trace span
  (`client_kind`). Two counters of `/metrics` count it: `threads_created_total{client}` and `user_messages_total{client}`,
  with `unknown` for no kind. The device is personal data. The app picks it once per install. The edge binds it to the
  person's account (*verified 2026-12-03* from the edge's and the identity provider's source). For `agent` it is a run's id
  (*unverified*: that certificate is still a proposal). So the orchestrator keeps it in the thread's job ledger only. No
  event, export, answer of the API, span or metric carries it. A request that did not come through the edge records no
  client, and neither does a token in `jwt_or_edge`.
