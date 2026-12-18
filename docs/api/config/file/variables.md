# Variables over the file

The environment variables of [`orchestrator/bin/orchestrator`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#environment) still work, over the file.

- A flag or variable that is set wins over the file, which wins over the default. The process logs one warning per variable naming the variable and the key, never the value. `ORCH_ROLE`, `ORCH_INSTANCE_ID`, `RUST_LOG` and `HOSTNAME` are logged at info.
- Each is read with its own parser first (`ORCH_STEPS_RECORD_IO=yes` is `true`; `ORCH_SURFACES` is a comma list). A value that does not parse is an error naming the variable.
- A variable that says what the file says, or that the file names as `{ env: NAME }`, overrides nothing.
- The `ORCH_MODEL_*` variables are the endpoint `default`: they add it to the file's other endpoints. When the file has one of that name, they override its keys. `ORCH_TITLE_MODEL` is `tasks.title.model` (with `tasks.title.endpoint: default` when the file has none).
- A variable of a group whose first key is not set is read and left out. Examples are a registry timeout with no registry URL, the model timeout with no base URL, a webhook age with no secrets.
