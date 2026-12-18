# Webhooks: known-answer vectors

The unit tests of `orch-surface-webhook` (`signature.rs`) check these against the code. Computed with OpenSSL 3 on 2026-09-30.

| # | Secret | Timestamp | Body | Signature (`sha256=` + hex) |
|---|---|---|---|---|
| 1 | `dev-webhook-secret-0123456789abcdef0123` | `1790800000` | the example's `$BODY` (compact, 250 bytes, no trailing newline) | `e7ff72c4411e69debb1f634a339e7c884641e4ada663a42369deead91e617944` |
| 2 | `Jefe` | none: the message is `what do ya want ` + `for nothing?` (RFC 4231 case 2) | | `5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843` |

The idempotency key of vector 1, `sha256("1790800000." + body)`, is `08b2184adb33f0056f3916d368f0654c615b595995a9fa1089737788724a0db5`.

Skew, with a clock at `T` and `WEBHOOK_GENERIC_MAX_SKEW_SECS` = 60: `T-60`, `T`, `T+60` are accepted. `T-61`, `T+61`, `+T`, ` T`, `T.0`, `-1`, the empty string and a 13-digit number are `401`, even signed as written. With two secrets `new,old`, a signature by either is accepted and by a third is `401`.
