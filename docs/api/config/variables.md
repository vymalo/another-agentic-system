# Configuration: variables over the file

Part of [the configuration file](../config.md).

A flag or variable that is set wins over the file, which wins over the default. The process logs one warning per variable, naming the variable and the key, never the value.

- Each variable is read with its own parser first (`ORCH_STEPS_RECORD_IO=yes` is `true`; `ORCH_SURFACES` is a comma list). A value that does not parse is an error naming the variable.
- `ORCH_ROLE`, `ORCH_INSTANCE_ID`, `RUST_LOG` and `HOSTNAME` are logged at info.
- A variable that says what the file says, or that the file names as `{ env: NAME }`, overrides nothing.
- The `ORCH_MODEL_*` variables are the endpoint `default`: added to the file's endpoints, or overriding its keys when it has one of that name. `ORCH_TITLE_MODEL` is `tasks.title.model` (with `tasks.title.endpoint: default` when the file has none).
- A variable whose group has no first key set is read and left out. Examples: a registry timeout with no registry URL, a webhook age with no secrets.
