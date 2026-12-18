# Webhooks: GitHub adapter (`POST /webhooks/github`)

Part of [webhooks: CI results](../webhooks.md).

Configure a repository (or organisation) webhook with:

- the payload URL `https://<orchestrator>/webhooks/github`;
- content type `application/json`;
- a secret that is a value in `WEBHOOK_GITHUB_SECRETS`;
- the events **Check runs** and **Workflow runs**.

Do not subscribe to *Check suites*. A suite is named by its app (`github-actions`), not a check, so it would name every check of that app alike. A delivery of it is acknowledged and stored nowhere.

## Request

| Header | Use |
|---|---|
| `X-Hub-Signature-256` | `sha256=` + hex `HMAC-SHA-256(secret, raw body)`. Checked first. Missing or wrong: `401`, nothing stored. |
| `X-GitHub-Event` | Selects the parser for the body. Not signed: whoever holds a captured delivery can change it, so the body must be what that event's parser demands (a `check_run` header on a `workflow_run` body is `400`). |
| `X-GitHub-Delivery` | Unique per delivery, and a redelivery keeps it. Not signed, so only logged. The idempotency key comes from the signed body. |

The signature is over the body alone, with no timestamp:

```sh [terminal]
printf '%s' "$BODY" | openssl dgst -sha256 -hmac "$SECRET" -r | cut -d' ' -f1
```

GitHub's documented vector (a unit test of `signature.rs`): secret `It's a Secret to Everybody` and payload `Hello, World!` (no newline) give `sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17`.

Next: [events accepted](github-events.md), [rules for a report](github-report-rules.md), [response codes](github-response-codes.md).
