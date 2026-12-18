# GitHub webhook fixtures

**These are synthetic, not recorded.** They were written by hand on 2026-09-30, shaped after GitHub's documented schemas. They use REST objects for check suites, check runs and workflow runs, and the `ping` event's `zen`, `hook_id`, `hook`. No real delivery was available, so it is unverified that a live payload has exactly these members ([ADR 0017](../../../../../docs/architecture/09-architecture-decisions.md), [`webhooks.md`](../../../../../docs/api/webhooks/github-adapter-post-webhooks-github.md#verified-and-unverified-2026-09-30)). They carry many members the route does not read, and some `null` where GitHub sends `null`. When a real delivery is recorded (GitHub's "Recent Deliveries"), replace the matching file, keep the name and delete this paragraph for it.

File names are `<X-GitHub-Event>.<action>[.<variant>].json`. `tests/github.rs` states what each must do. Times are of 2026-09-30, so a test on the real clock (the binary's smoke test) dates them again. The crate's tests hold a clock at 2026-09-30T12:00:00Z.

Not stored: `check_suite.completed.success` (a suite is acknowledged only), the two `fork` fixtures (code from another repository), and `workflow_run.completed.unnamed` (a `null` name). `Acme/Widgets` is capitalised on purpose: the repository key is lower case.
