# The orchestrator's configuration file: Every key (continued) (5 of 10)

[All parts](../every-key-continued-3.md)

**Process overrides.** `ORCH_ROLE` and `ORCH_INSTANCE_ID` (and their flags `--role`, `--instance-id`) stay after the
deprecation: they describe one process, not the deployment, and a control plane and its workers share one file. They
win over the file and log at `info`, not `warn`.

**Inventory** (verified 2026-10-02 at `9dddfc1` against `orchestrator/bin/orchestrator/src/config.rs`, now `config/args.rs`; every
`#[arg(env = …)]` and `logging.rs`). The code declares 52 variables as flags with an environment fallback (one of them,
`HOSTNAME`, hidden). `EnvFilter` reads `RUST_LOG`. That makes 53 names. 51 map to a key above; `HOSTNAME` and `RUST_LOG`
do not. No other crate of `orchestrator/` reads the environment outside tests and test helpers.
