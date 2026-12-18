# Uploads: the redirect answer and its URL

Part of [downloads](downloads.md).

**The answer:** `302` with `Location` the presigned `GET`. `Cache-Control` is `private, no-store` (the two link routes set `no-store` on everything). `Referrer-Policy` is `no-referrer`: verified in the specifications, unverified in a browser. There is no body and none of a file's headers, because those are the bucket's.

**The URL** lives `artifacts.s3.presignTtlSecs` (300; 30 to 3600). On the two link routes it lives at most 60 seconds. A revoked link then stops within a minute, since an issued URL cannot be recalled. It signs `host` and three query members:

| Member | Value |
|---|---|
| `response-content-disposition` | `inline` for a preview type without `?download=1`, else `attachment`, with the cleaned name (printable-ASCII `filename` and RFC 5987 `filename*`); no usable name: `artifact-<8 hex digits>` |
| `response-content-type` | The kept type for a preview type (`text/plain` and `application/json` with `; charset=utf-8` when shown), `application/octet-stream` otherwise |
| `response-cache-control` | `private, max-age=<the URL's life>`. The streamed route's immutable year is lost for a redirected file |

**Not added by the bucket** (verified for RustFS): `nosniff`, `Content-Security-Policy: default-src 'none'; sandbox` and CORS. The chart's proxy adds `nosniff`, the policy and `no-referrer` to every answer it gives (its own 413 and 502 included), and CORS only for `rustfs.ingress.corsOrigins`.
