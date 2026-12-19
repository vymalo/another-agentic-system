# A GitHub App's webhooks

Each person's GitHub App posts its events to `POST /github/apps/{hook}/webhook` ([ADR 0136](../../architecture/09-architecture-decisions.md)). `{hook}` is a random id of the orchestrator's own, minted before the App's manifest is sent.

**Status:** built and mounted. The surface is `webhook-github-apps` (`orch-surface-webhook`, `github_apps`), over a Postgres ledger. It is off unless `server.surfaces` names it and `webhooks.githubApps` and `provisioner` are set.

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

## Where the App and its secret come from

The orchestrator finds the App of a `{hook}` in the platform's registry, `GET /v1/github-apps/by-hook/{hook}`, with the same identity as its other calls to the platform (`provisioner`). The answer holds ids, a slug, the person, the scope and the path of the App's secrets, never a secret. The orchestrator then **reads** `webhook_secret` at that path in OpenBao KV v2 over its pod's Kubernetes login. The path must be `<webhooks.githubApps.secretsPath>/<app>/webhook`: the App's private key is at another path, which the orchestrator neither reads nor may read. The orchestrator keeps the App and its secrets for a minute, so a rotation shows within a minute. While a rotation lasts, the version before the current one verifies too. [The OpenBao policy the owner adds](https://github.com/vymalo/another-agentic-system/blob/main/orchestrator/crates/github-apps/docs/openbao-policy.md) is read only.

## Where an event goes

The inbox worker routes each stored event to the owner of the App, and to nobody else:

| Decision | Does |
|---|---|
| `start` | Puts the message in the owner's run for the issue or pull request, or starts one on the Kombi the App is for: the App's own, else the one `kombi:<name>` names, else `webhooks.githubApps.defaultAgent`. |
| `continue` | Wakes the run that pushed the pull request: the run whose gate watches the CI of the review's head commit. No such run: nothing starts. |
| `notify`, `ci`, `ignored` | Starts nothing. |

The message has a typed part written by the orchestrator from fields checked for their shape, then what the person wrote in a quote that cannot be closed, after a line that says it is data. It carries the idempotency key `github-app:{hook}:{delivery}`.

Not built: the catch-up of failed deliveries, a notification for an event that only notifies, and the bind of a pull request to the run that opened it when the run keeps no CI watch.
