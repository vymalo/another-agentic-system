# Generic route: conclusions and answers

## Conclusions

GitHub's check-run vocabulary; the set is closed. `success`, `neutral` and `skipped` pass the gate. `failure`, `cancelled`, `timed_out`, `action_required` and `stale` do not.

## Response codes

| Code | When |
|---|---|
| `202` | Valid signature and body, also for a repeat. Stored once. "Received", not "applied" |
| `400` | Valid signature, bad body (malformed JSON, a bad field, `version` not `1`, bad `sha`, unknown `conclusion`). An RFC 9457 problem |
| `401` | A header missing, a bad timestamp or one outside the skew, no secret matches, or not a `POST` |
| `408` | The request did not arrive within 10 seconds |
| `413` | The body is over 256 KiB |

A report that arrives before its job's commit is known is kept (up to `INBOX_PARKED_TTL_SECS`, default a day) and applied then. Do not retry a `202`. On a `401`, fix the secret or the clock.
