# AG-UI binding: Verification (the gate) (8 of 12)

[All parts](../verification-the-gate.md)

- **The content** is `{name, conclusion, passed, sha, shortSha, provider, repository, branch?, url?, summary?, at}`.
  `conclusion` is one of the closed set of [`webhooks.md`](../../webhooks/answers.md#conclusions) (plus `startup_failure`, which only
  GitHub reports), `passed` says whether it counts as a pass (`success`, `neutral` and `skipped`), so a renderer never
  needs its own table and an unknown future conclusion still has a `passed`. `sha` is the full hash and `shortSha` its
  first seven characters; `repository` is the normalised key (`host/owner/name`); `provider` is `generic` or `github`.

- **Untrusted text.** `name`, `branch` and `summary` are written by whoever runs the CI: a renderer shows them as plain
  text, never as markup, never as a link, never as instructions. `url` is passed on only when it is an absolute
  `http` or `https` URL (the webhook keeps only those; the projection checks again, because the log is data), and a
  renderer shows it as a link to the run.
