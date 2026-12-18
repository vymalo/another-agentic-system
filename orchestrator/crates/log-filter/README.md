# orch-log-filter

The log filter of the orchestrator's processes. What `RUST_LOG` means, in one place, so the binary and the tests that search the logs for a secret use the same function.

```rust
let filter = orch_log_filter::env_filter(std::env::var("RUST_LOG").ok().as_deref());
```

`rmcp`, the MCP library, logs what it sees. A server a person typed can make it say what it likes. At `info` it logs the server's own `instructions` (which can echo the `Authorization` it was sent). At `warn` and `error` it logs the URL of a failed request and any message the server sends. A person's URL can hold a secret in its path. At `debug` and `trace` everything. The orchestrator's own lines (`orch_tools_mcp`, `orch_surface_thread_tools`) say what happened with no URL and no word the server chose. So the library's are off:

| `RUST_LOG` | The filter |
|---|---|
| unset, empty, `info` (the chart's `logLevel`), or does not parse | `info,rmcp=off` (`DEFAULT_FILTER`) |
| `trace` | `trace,rmcp=off` |
| a directive whose target is `rmcp` or starts `rmcp::` (`info,rmcp=warn`) | as written: the operator asked for the library's lines, which puts a stranger's words and failed-request URLs in the logs where people add servers |

See: [API at a glance and tests](docs/api.md).
