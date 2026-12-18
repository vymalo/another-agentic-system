# Webhooks: CI results

How a CI system reports a check run on a pushed commit to the orchestrator ([ADR 0017](../architecture/09-architecture-decisions.md)). Two routes, one meaning: a signed report that a named check finished with a conclusion for a commit. The gate decides ([ADR 0018](../architecture/09-architecture-decisions.md)).

**Status:** built (`orch-surface-webhook`). The GitHub adapter was built on **synthetic** payloads ([verified and unverified](webhooks/github-adapter-post-webhooks-github.md)).

## Routes

| Surface (`ORCH_SURFACES`) | Route | Sender | Signature | Body limit |
|---|---|---|---|---|
| `webhook-github` | `POST /webhooks/github` | GitHub | `X-Hub-Signature-256` over the raw body | 5 MiB |
| `webhook-generic` | `POST /webhooks/ci` | any CI | `X-Vymalo-Signature-256` over `"<ts>.<body>"` | 256 KiB |
| `webhook-github-apps` | `POST /github/apps/{hook}/webhook` | a person's GitHub App | `X-Hub-Signature-256` under the App's own secret | 5 MiB |

Both are machine routes: no user identity; `X-Auth-Request-Email` is never read.

The signature is checked on the raw bytes **before anything is stored**. A report cannot start a job. A valid one changes only a check result.

## More

- [The generic route: headers and body](webhooks/generic.md), [conclusions and answers](webhooks/answers.md)
- [A worked example](webhooks/example.md) and [known-answer vectors](webhooks/vectors.md)
- [Secrets](webhooks/secrets.md)
- [Which reports count, and reading a request](webhooks/gate.md)
- [GitHub adapter (`POST /webhooks/github`)](webhooks/github-adapter-post-webhooks-github.md)
- [A GitHub App's webhooks (`POST /github/apps/{hook}/webhook`)](webhooks/github-apps.md)
