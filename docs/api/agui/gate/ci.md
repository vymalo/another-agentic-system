# CI results (`vymalo.ci`)

When a CI system reports on a commit ([`webhooks.md`](../../webhooks.md)), the orchestrator logs a `ci_result` and the projection shows a `vymalo.ci` card **for every report**. Some reports the gate counts (the pushed commit, a required name). Others it does not (another commit, a check nobody asked for, a repeat). What the gate made of a report is the `vymalo.check` card of source `ci` beside it.

- **Id** `ci-<provider>-<sha>-<name>-<seq>`, unique per report: the provider (`generic` or `github`), the full 40-digit hash, the check's name and the report's `seq`.
- **Never replaces.** The snapshot says `replace: false`, so a rerun, a repeat or a forged report leaves the earlier card, red evidence included. The gate's verdict is the `vymalo.check` card of source `ci`, replaced in place. The card is the orchestrator's (no `subagentRunId`), actor `system`.
- **Content** `{name, conclusion, passed, sha, shortSha, provider, repository, branch?, url?, summary?, at}`. `conclusion` is one of the closed set of [`webhooks.md`](../../webhooks/answers.md#conclusions) plus `startup_failure` (GitHub only). `passed` is true for `success`, `neutral` and `skipped`, so a renderer needs no table. `sha` is the full hash, `shortSha` its first seven characters, `repository` the normalised `host/owner/name`.
- **Untrusted text.** `name`, `branch` and `summary` come from whoever runs the CI: plain text, never markup, a link or instructions. `url` is passed on only when it is an absolute `http` or `https` URL (the webhook keeps only those; the projection checks again).
