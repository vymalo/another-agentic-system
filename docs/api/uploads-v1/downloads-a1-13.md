# A2A extension: uploads (v1): Downloads (A1), part 13

Part 13 of [A2A extension: uploads (v1): Downloads (A1)](downloads-a1.md).

`artifacts.s3.downloads: redirect` must not be set for a deployment that serves the stock web until A3 is done. A control plane that starts with it logs one warning that says so.
- **Owner actions in the cluster that the chart cannot take** (*unverified* for netcup): **Traefik's own access log** is the cluster's configuration. Its request line carries the query string (the signature) unless the field is dropped (Traefik v3's reference lists `accesslog.fields.queryParameters.defaultMode`, default `keep`). **Traefik's entrypoint `readTimeout`** (v3's default is 60 s) bounds how long a request body may take to arrive. So a large `PUT` on a slow link is cut there. And **consider a read-only credential for the signer** (the 6b review): today the key that signs the public `GET`s is the read/write one that `put`. `delete` and the presigned `PUT`s need; a signer for downloads only is a second key, and the chart does not provision RustFS's IAM.

Next: [part 14](downloads-a1-14.md).
