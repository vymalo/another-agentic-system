# A2A extension: uploads (v1): Downloads (A1), part 7

Part 7 of [A2A extension: uploads (v1): Downloads (A1)](downloads-a1.md).

| | |
|---|---|
| **What the bucket does not add** | `X-Content-Type-Options: nosniff`, `Content-Security-Policy: default-src 'none'; sandbox` and the CORS headers are not on a presigned answer (*verified 2026-10-14* for RustFS): the chart's files-host proxy adds `nosniff`, the policy and `no-referrer` (step 6c) to every answer it gives, its own 413 and 502 included (not to the 400 and the `OPTIONS *` that Go's HTTP server answers before Caddy sees the request), and the CORS headers for the origins of `rustfs.ingress.corsOrigins` alone. |

Next: [part 8](downloads-a1-8.md).
