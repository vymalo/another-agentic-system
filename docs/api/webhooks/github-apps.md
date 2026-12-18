# A GitHub App's webhooks

Each person's GitHub App posts its events to `POST /github/apps/{hook}/webhook` ([ADR 0135](../../architecture/09-architecture-decisions.md)). `{hook}` is a random id of the orchestrator's own, minted before the App's manifest is sent.

**Status:** built as a library (`orch-surface-webhook`, `github_apps`) and a Postgres ledger. Not mounted by the binary yet.

## The checks, in order

| Step | Fails with | Stored |
|---|---|---|
| `{hook}` is known | 404, body not read | No |
| Body at most 5 MiB, read within 10 s | 413, 408 | No |
| `X-Hub-Signature-256` matches the current or the previous secret | 401 | No |
| `X-GitHub-Hook-Installation-Target-ID` is the hook's App id | 401 | No |
| Same delivery id, or same body digest, seen before | 202 | No |
| The event's own date is over 3 days old | 202 | No |
| Otherwise: inbox row committed, then | 202 | Yes |

`ping` is 204. A store failure is 503, and GitHub keeps the delivery as failed. GitHub keeps `X-GitHub-Delivery` on a redelivery, so the id catches it. The digest catches a captured body sent under a new id.

## What starts work

Only an `OWNER`, `MEMBER` or `COLLABORATOR` starts or continues a run, by the label `kombi` (or `kombi:<name>`) or a mention of the bot. Anyone else only notifies. The App's own events are never stored.

Per App and hour: 10 starts, 3 starts per sender, 600 deliveries acted on. Past a limit a start is stored as a notification. The counts come from stored rows, with no timer. Each value is in `GithubAppsConfig`.

## What it stores

A typed part: repository, number, sender, association, link. Issue, comment and review text goes in a separate field, at most 8 KiB, as untrusted data. CI results (`check_run`, `workflow_run`) take the same path and key as `POST /webhooks/github`.

Not built: the thread routing of the worker, mounting in the binary, and the catch-up of failed deliveries.
