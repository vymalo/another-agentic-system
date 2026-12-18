# Signed turns (v1): what the proposal asks of adam

Part of [A2A extension: signed turns (v1)](../signed-turns-v1.md); the rows are on [their page](rows.md).

- The rows are **every committed row of the run, a person's too** (`steer/v1` inserts them), so the chain is recomputable from the rows. *Unverified.*
- A **statement**: a detached JWS (same header rules and keys) over `{typ: "adam-turns/v1", run, cnv, len, chain}`, with `len` the row count and `chain` the hash `h(len-1)`. A prefix of a valid chain is valid, so the chain alone cannot show that the last rows were dropped. The orchestrator cannot check `adam-head/v1`. **Once the card lists the URI, the statement is required.**
- Whether a task's message carries the **whole transcript re-signed under this task's run** (decision 5) or only the rows it committed is *unverified until T4*.
