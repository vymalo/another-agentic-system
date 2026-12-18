# API at a glance and tests

| Item | What |
|---|---|
| `effective(Option<&str>) -> String` | the filter as text, for `RUST_LOG` |
| `env_filter(Option<&str>) -> EnvFilter` | the `tracing-subscriber` filter |
| `env_filter_from_env()` | `env_filter` of the process's `RUST_LOG` |

Used by the binary (`bin/orchestrator/src/logging.rs`) and, as a dev-dependency, by the sentinel tests of `orch-surface-thread-tools`. **Tests** (`cargo test -p orch-log-filter`): the rule for each shape of `RUST_LOG` (four ways of naming `rmcp`, one that does not parse) and, through a real subscriber, that no event of target `rmcp::...` reaches the log at any level unless the operator named it.
