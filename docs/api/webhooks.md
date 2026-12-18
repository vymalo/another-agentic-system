# Webhooks: CI results

How a CI system reports the result of a check run on a pushed commit to the orchestrator
([ADR 0017](../architecture/09-architecture-decisions.md)). Two routes, one meaning: a signed report
that a named check finished with a conclusion, for a commit in a repository. The orchestrator
matches it to the job that pushed that commit and lets the gate decide
([ADR 0018](../architecture/09-architecture-decisions.md)).

> Status (2026-09-30): **both routes are built** (MVP slices 6 and 9; `orch-surface-webhook`, the surface names
> `webhook-generic` and `webhook-github`). The GitHub adapter was built against **synthetic** payloads shaped after
> GitHub's documented schemas, not recorded deliveries (see [Verified and unverified](webhooks/github-checked-against.md)).
> Facts about GitHub are marked *verified* with a date and a source, or *unverified*.

## Routes

| Surface (`ORCH_SURFACES`) | Route | Sender | Signature | Body limit |
|---|---|---|---|---|
| `webhook-github` | `POST /webhooks/github` | GitHub webhooks | `X-Hub-Signature-256` over the raw body | 5 MiB |
| `webhook-generic` | `POST /webhooks/ci` | any CI | `X-Vymalo-Signature-256` over `"<ts>.<body>"` | 256 KiB |

Both are machine routes: no user identity, no cookie, and `X-Auth-Request-Email` is never read. The
edge must route `/webhooks/*` to the orchestrator without injecting an identity header. A route is
mounted only when its name is in `ORCH_SURFACES`, and its secret variable is then required
(`WEBHOOK_GITHUB_SECRETS`, `WEBHOOK_GENERIC_SECRETS`; up to two comma-separated secrets, for
rotation; a missing one is exit 78, and so is a third secret, and so is a secret shorter than 32 bytes:
`openssl rand -hex 32`). Each secret is trimmed, and a blank one counts for nothing. A signature is accepted if it
matches either secret. A `worker` role serves no routes and does not need the secrets. The secrets are never logged
and never in a `Debug` or an error message.

**Nothing counts unless the gate names it.** A gate that requires `ci` must name at least one check in `ci.required`
(the check's name for GitHub's `check_run`, the workflow's name for `workflow_run`, the `name` of a generic report):
the orchestrator does not start (exit 78) with a deployment or an agent entry that requires `ci` without names
(`ORCH_CI_REQUIRED` names them for the deployment), and a per-thread request that adds `ci` on top of a policy with
none is a `400`. Only a named check decides; every other report is a card and nothing else. (The rule that "the first
completed report decides" was dropped on 2026-09-30: it let a red commit pass on a `skipped` report of another check,
or of another workflow.) A process that mounts neither webhook surface does not honour `ci` at all: it refuses
it, in every layer and per thread, with "no CI webhook surface is mounted (ORCH_SURFACES)".

**Reading a request is bounded.** The body is read incrementally up to the route's limit, never sized from the
`Content-Length` the sender declares, and the whole request must arrive within 10 seconds (`408`, nothing stored).
The refusals are logged once per 30 seconds per route at `warn`, with the number that were held back; the others are
`debug`.

The signature is checked on the bytes as received, **before anything is stored**. The body is a
report about a commit; it cannot start a job, and the only thing a valid report changes is a check
result.

## Generic signed shape (`POST /webhooks/ci`)

### Headers

| Header | Value | Notes |
|---|---|---|
| `Content-Type` | `application/json` | |
| `X-Vymalo-Delivery` | any short visible text (a UUID is fine) | **Optional, and only logged.** It is not signed, so it cannot be what makes a delivery new: anyone who captured a request could replay it under a fresh id. The idempotency key is the SHA-256 (lower-case hex) of the signed string `"<ts>.<body>"`: the same timestamp and body are one delivery, whatever the header says or whether it is there at all |
| `X-Vymalo-Timestamp` | Unix time, whole seconds | ASCII digits only (no sign, blank or fraction; at most 12). Must be within plus or minus `WEBHOOK_GENERIC_MAX_SKEW_SECS` (default 300, at least 1; the boundary is inclusive) of the orchestrator's clock |
| `X-Vymalo-Signature-256` | `sha256=` + lowercase hex | `HMAC-SHA-256(secret, "<ts>.<body>")`, where `<ts>` is the exact `X-Vymalo-Timestamp` text, then a full stop, then the raw body bytes |

### Body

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

| Field | Type | Required | Meaning |
|---|---|---|---|
| `version` | integer | yes | Always `1`. Another value is refused |
| `repository` | string (URL) | yes | The repository. Normalised to the key `host/owner/name` (lower-cased, without `.git` or a trailing slash) |
| `sha` | string | yes | The commit the check ran on: 40 hexadecimal characters (case-insensitive; stored lower-case) |
| `branch` | string | no | The branch, for display. It is **not** used to find the job |
| `name` | string | yes | The check's name (`ci/build`). It is what `gate.ci.required` lists. Not blank |
| `conclusion` | string | yes | One of the eight values below, in lower case. Anything else is a `400` |
| `url` | string (URL) | no | A link to the run, shown on the card. Only `http` and `https` are kept |
| `summary` | string | no | A short text, shown on the card and quoted as untrusted data in a rework prompt. Truncated to 16 KiB (at a character boundary) |

Unknown members are ignored, so a sender can add fields without breaking; a required member that is missing or mistyped is a `400`.

### Conclusions

The set is closed. It is GitHub's check-run vocabulary, so both routes speak it.

| Conclusion | Passes the gate? |
|---|---|
| `success` | yes |
| `neutral` | yes |
| `skipped` | yes |
| `failure` | no |
| `cancelled` | no |
| `timed_out` | no |
| `action_required` | no |
| `stale` | no |

Everything that is not `success`, `neutral` or `skipped` fails. A failed report sends the job back
to the agent with the report's `name`, `conclusion`, `url` and `summary` as findings, until
attempts are spent. Which reports are counted is the gate's `ci.required`: only those names count, and all must pass
(a gate that requires `ci` names at least one, see above). Every report gets a card in the chat, one of its own
(the card's id is made of the provider, the commit, the name and the report's place in the log, and it never
replaces another: [`agui.md`](agui/verification-the-gate/ci-results-vymaloci.md#ci-results-vymaloci)); the verdict of the gate is the `vymalo.check` card of
source `ci`.

### Response codes

| Code | When | Stored? |
|---|---|---|
| `202 Accepted` | The signature and body are valid. Also for a repeat of the same timestamp and body | Once |
| `400 Bad Request` | The signature is valid but the body is not: malformed JSON, a missing or mistyped field, a `version` other than `1`, a bad `sha`, a `conclusion` outside the list. An RFC 9457 problem | No |
| `401 Unauthorized` | A header is missing, the timestamp is not plain digits or is outside the skew window, or the signature matches no configured secret. Also a request that is not a `POST`, because the guard comes first | No |
| `408 Request Timeout` | The request did not arrive within 10 seconds (a body that trickles in, or stalls) | No |
| `413 Content Too Large` | The body is over 256 KiB | No |

A `202` means "received", not "applied": the report is matched to a job by a worker, and a report
that arrives before the job's commit is known is kept (up to `INBOX_PARKED_TTL_SECS`, default a
day) and applied when it is. The sender does not need to retry a `202`. On a `401` it should fix
the secret or the clock rather than retry.

### Worked example

Take the secret `dev-webhook-secret-0123456789abcdef0123` (the compose stack's; a real one is
`openssl rand -hex 32`), the timestamp `1790800000` and the body above, written to
`body.json` with no trailing newline (the signature covers every byte; `printf` adds none, an
editor often does):

```sh [terminal]
SECRET=dev-webhook-secret-0123456789abcdef0123
TS=1790800000
BODY='{"version":1,"repository":"https://github.com/acme/widgets","sha":"0123456789abcdef0123456789abcdef01234567","branch":"agent/fix-flaky-test","name":"ci/build","conclusion":"success","url":"https://ci.example.com/runs/42","summary":"212 tests passed"}'

# the signature: HMAC-SHA-256 over "<ts>.<body>", as lowercase hex
SIG=$(printf '%s.%s' "$TS" "$BODY" | openssl dgst -sha256 -hmac "$SECRET" -r | cut -d' ' -f1)
echo "$SIG"
```

This prints (computed with OpenSSL on 2026-09-30):

```text
e7ff72c4411e69debb1f634a339e7c884641e4ada663a42369deead91e617944
```

Post it, with the current time in place of the fixed one (the fixed timestamp is outside the skew
window of a live orchestrator, so use `TS=$(date +%s)` and recompute `SIG`):

```sh [terminal]
TS=$(date +%s)
SIG=$(printf '%s.%s' "$TS" "$BODY" | openssl dgst -sha256 -hmac "$SECRET" -r | cut -d' ' -f1)
curl -sS -i https://orchestrator.example.com/webhooks/ci \
  -H 'Content-Type: application/json' \
  -H "X-Vymalo-Timestamp: $TS" \
  -H "X-Vymalo-Signature-256: sha256=$SIG" \
  --data-binary "$BODY"
```

`--data-binary` sends the bytes exactly as they are signed; `-d` would strip newlines. Expect
`202`. Change one byte of the body, or send an old timestamp, and expect `401` and no stored
report. The dev script [`dev/ci-webhook.sh`](../../dev/ci-webhook.sh) does this for either shape, and `dev/ci-e2e.sh`
uses it to drive a gated job to `done`.

### Known-answer vectors

The signature is `HMAC-SHA-256(key = secret, message = "<timestamp>.<body>")`, lowercase hex. These are
checked by the unit tests of `orch-surface-webhook` (`signature.rs`) against the implementation, and were
computed with OpenSSL 3 on 2026-09-30 (`printf '%s.%s' "$TS" "$BODY" | openssl dgst -sha256 -hmac "$SECRET" -r`).

| # | Secret | Timestamp text | Body | Signature (`sha256=` + hex) |
|---|---|---|---|---|
| 1 | `dev-webhook-secret-0123456789abcdef0123` | `1790800000` | the `$BODY` of the worked example above (compact, 250 bytes, no trailing newline) | `e7ff72c4411e69debb1f634a339e7c884641e4ada663a42369deead91e617944` |
| 2 | `Jefe` | none: the message is the two parts of RFC 4231 test case 2, `what do ya want ` and `for nothing?` | | `5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843` (the algorithm's own vector) |

The idempotency key of vector 1 is `sha256("1790800000." + body)` in lower-case hex,
`08b2184adb33f0056f3916d368f0654c615b595995a9fa1089737788724a0db5` (`printf '%s.%s' "$TS" "$BODY" | openssl dgst -sha256`).

Skew vectors, for a clock at `T` and `WEBHOOK_GENERIC_MAX_SKEW_SECS` = 60 (the tests hold the clock):
timestamps `T-60`, `T`, `T+60` are accepted; `T-61`, `T+61` are `401`; `+T`, ` T`, `T.0`, `-1`, the empty
string and a 13-digit number are `401` even when signed exactly as written. Two secrets `new,old`: a
signature by either is accepted, by a third is `401`.

## More of this page

These sections are on pages of their own:

- [GitHub adapter (`POST /webhooks/github`)](webhooks/github-adapter-post-webhooks-github.md)
- [GitHub events accepted](webhooks/github-events.md)
- [Members of a GitHub report](webhooks/github-event-members.md)
- [Rules for a GitHub report](webhooks/github-report-rules.md)
- [GitHub response codes](webhooks/github-response-codes.md)
- [GitHub, checked against](webhooks/github-checked-against.md)
- [GitHub, not checked](webhooks/github-not-checked.md)
