# One generic delivery

The guard runs first and writes nothing. Every refusal is an RFC 9457 problem.

| Check | Refusal |
|---|---|
| `X-Vymalo-Signature-256` and `X-Vymalo-Timestamp` present (`X-Vymalo-Delivery` is optional, only logged, unsigned) | 401 |
| timestamp is ASCII digits within the skew of `App`'s clock (inclusive) | 401 |
| body at most 256 KiB, declared or not; the whole request within the 10 s read timeout. The buffer grows with what arrives, not from `Content-Length` | 413; 408 |
| signature is the HMAC-SHA-256 of `"<timestamp>.<body>"` under either secret, constant time against every secret | 401 |

Then the handler runs on the verified bytes only (it refuses if it finds none, so a route cannot be mounted without its guard). The body is `{version: 1, repository, sha, branch?, name, conclusion, url?, summary?}` with one of eight conclusions and a name of at most 256 bytes (400). `App::receive("generic", <key>, CiReport)` stores the report and answers **202**: received, not applied.

The key is the SHA-256 (hex) of the signed string. So a repeat of the same timestamp and body is stored once (the first wins) whatever delivery id it carries.
