# The log filter

Part of [Logs and traces](../logs-and-traces.md), after [lines](lines.md).

Verbosity is not a configuration key: it is `RUST_LOG`, a process override ([variables](../../../api/config/every-key-continued-3/variables-that-are-not-keys.md#variables-that-are-not-keys)). The chart renders one value into it:

```yaml [my-values.yaml]
orchestrator:
  logLevel: info   # RUST_LOG
```

- **Unset or empty:** `info,rmcp=off`.
- **Set:** `rmcp=off` is **added**, unless your filter names `rmcp` (target `rmcp` or `rmcp::…`); then it is yours whole ([`orch-log-filter`](../../../../orchestrator/crates/log-filter/src/lib.rs)).

`rmcp` is the MCP library. It logs what servers say. At `info` that is their `instructions`. At `warn` and `error` it is the **URL** of a failed request, which can carry a secret in its path. At `debug` and `trace` it is every message. **Naming `rmcp` where people add servers puts a stranger's words and URLs in your logs.** The trade is yours.

Raise one pod (*unverified*; restarts that pod):

```sh [terminal]
kubectl -n another-agentic-system set env deploy/another-agentic-orchestrator RUST_LOG=info,orch_app=debug
```
