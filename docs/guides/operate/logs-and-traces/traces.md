# No trace export yet

Part of [Logs and traces](../logs-and-traces.md). **The orchestrator exports no traces.** No OpenTelemetry crate is in any manifest and the outbox has no `traceparent` column, so a trace context cannot cross it. The request span, request id and thread id tie a task's lines together, not a trace (open question 27).

So **a slow task cannot be followed as one trace across a control plane and a worker.** Use:

- **`role` and `instance`** on every line.
- **A request span at `debug`**: `method`, `uri`, `version`, `request_id` (from the caller's `X-Request-Id`, empty if none) ([`trace.rs`](../../../../orchestrator/crates/api/src/trace.rs)). Not emitted at the chart's `info`.
- **No capability in a path.** In `uri` the token of `/s/`, `/api/shared/`, `/api/public/shared/`, `/agui/shared/` and `/agui/public/shared/` is `…`, and so are the OAuth callback's `code`, `state`, `iss`. A share link is a working credential until it expires.

## Follow one task by hand (unverified)

```sh [terminal]
kubectl -n another-agentic-system logs deploy/another-agentic-orchestrator -f
kubectl -n another-agentic-system logs -l app.kubernetes.io/instance=another-agentic-system \
  --tail=-1 | grep 0190aaaa-0000-7000-8000-000000000123
```

The thread id is a UUID (`GET /api/threads`); check the label selector against your render. Look for, in order: `orchestrator listening`, a refused configuration key, the dispatcher's lines for the thread, then the agent's or model's failure. A job that ends `blocked`, or a task that never starts: [Troubleshoot](../troubleshoot.md).
