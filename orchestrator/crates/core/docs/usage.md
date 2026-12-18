# Edge client and usage

## The client the edge stamped (ADR 0119)

`EdgeClient` holds a closed `ClientKind` (`phone`, `desktop`, `web`, `agent`) and a `DeviceId` (personal data; `Debug` hides it).

- `Input::UserMessage` and `Input::StopAndSend` take `edge`. `transition` writes the kind on the `user_message` (`clientKind`) and keeps kind and device in the ledger: `Job.edge_client`, `Job.thread_edge_client`, `Job.after_stop_edge_client` (a held text). `Job::next` keeps the thread's.
- `record_usage` writes the kind on usage events (`client_kind`). `usage_change`, `UsageRow` and `UsageMonthTotals::clients` carry it; `price_month` copies it into `PricedMonth::clients`.
- Literals need `edge: None`, `client_kind: None`, `client: None` or `clients: Vec::new()`.

## `UsageDay`, `UsageKind`, `UsageBreakdown` (ADR 0065)

- `UsageRow` and `UsageChange` gain `day` (UTC day of the latest event that changed the row) and `kind`.
- `UsageKind` is closed: `agent`, `sub_agent`, `asked_agent`, `title`, `description`, `embedding`, `memory_refinement`, `speech`. Nothing yet writes `sub_agent`, `embedding`, `memory_refinement` or `speech`.
- `usage_change` gives `asked_agent` to an event whose `path` starts with `ask-`, and the named kind to a small job's total (`ModelUsageTotalData.kind`, `UsageKind::is_small_job`). Every other event gets `agent`.
- `UsageBreakdown::of(month, by, rows, limit)` cuts a month by `UsageBy` (`day`, `kind`, `conversation`, `agent`) into `UsageGroup`s. Every cut adds up to `UsageMonthTotals::of`.
