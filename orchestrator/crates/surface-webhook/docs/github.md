# One GitHub delivery

**Guard.** `X-Hub-Signature-256` present (401); body at most 5 MiB (413) within the read timeout (408); `sha256=` and the hex HMAC-SHA-256 of the raw body under either secret, constant time (401).

**Handler,** on the verified bytes:

- no `X-GitHub-Event`: 400 (the header is unsigned and only selects the parser); `ping`: 204.
- `check_run` and `workflow_run` with `action` = `completed` become a `CiReport`. `check_run` gives `name`, `html_url`, `output.summary`; `workflow_run` gives `name`, `html_url`. The repository is `repository.html_url`, the commit `head_sha`. A conclusion outside the closed list, and `null`, is `failure`; `startup_failure` is its own failing one.
- Stored under `check_run:<id>:<completed_at>` or `workflow_run:<id>:<run_attempt>`: 202, also for a repeat, whatever `X-GitHub-Delivery` says.
- A payload lacking what it is read from: 400.

**202 and not stored:** every other event or action (`check_suite` included: it is named by an app, not a check), a `workflow_run` with no name, a run whose head repository is not the repository (a fork's), and an event dated before `now - WEBHOOK_GITHUB_MAX_AGE_SECS`.

Refusals are logged at `warn` once per 30 s per route, with the held-back count, and at `debug` otherwise.
