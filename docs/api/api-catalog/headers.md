# API catalogue: response headers

Part of [the API catalogue](../api-catalog.md).

| Header | Value | Why |
|---|---|---|
| `Content-Type` | As above | RFC 9727 section 4.2 |
| `Link` | `<{origin}/.well-known/api-catalog>; rel="api-catalog"` | Required on `HEAD` (section 2); sent on `GET` too |
| `Cache-Control` | `public, max-age=300` | A catalogue changes with a release. `maxAgeSecs` changes it, up to 86400 |
| `ETag` | A quoted SHA-256 prefix of the body | Replicas of one build answer alike |
| `Content-Length` | The body's length, on `GET` and `HEAD` | A client can size the answer from `HEAD` |
| `X-Content-Type-Options` | `nosniff` | The body is data |

A `HEAD` answer has the headers of `GET` and no body. A `304` has `Link`, `Cache-Control` and `ETag`, and no body.
