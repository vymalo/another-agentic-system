# The generic route (`POST /webhooks/ci`)

## Headers

| Header | Value |
|---|---|
| `Content-Type` | `application/json` |
| `X-Vymalo-Delivery` | Optional, **only logged** (it is not signed). The idempotency key is the SHA-256 (lower-case hex) of the signed string `"<ts>.<body>"`: the same timestamp and body are one delivery. |
| `X-Vymalo-Timestamp` | Unix seconds, ASCII digits only (at most 12). Within plus or minus `WEBHOOK_GENERIC_MAX_SKEW_SECS` (default 300, at least 1, inclusive) of the orchestrator's clock. |
| `X-Vymalo-Signature-256` | `sha256=` + lowercase hex of `HMAC-SHA-256(secret, "<ts>.<body>")`: the exact timestamp text, a full stop, the raw body bytes. |

## Body

```json
{
  "version": 1,
  "repository": "https://github.com/acme/widgets",
  "sha": "0123456789abcdef0123456789abcdef01234567",
  "branch": "agent/fix-flaky-test",
  "name": "ci/build",
  "conclusion": "success",
  "url": "https://ci.example.com/runs/42",
  "summary": "212 tests passed"
}
```

| Field | Required | Meaning |
|---|---|---|
| `version` | yes | Always `1` |
| `repository` | yes | URL, normalised to `host/owner/name` (lower-case, no `.git`) |
| `sha` | yes | 40 hex characters, stored lower-case |
| `branch` | no | For display. **Not** used to find the job |
| `name` | yes | The check's name, not blank. What `gate.ci.required` lists |
| `conclusion` | yes | One of the eight below, else `400` |
| `url` | no | A link on the card. Only `http` and `https` are kept |
| `summary` | no | On the card; quoted as untrusted data in a rework prompt. Cut at 16 KiB |

