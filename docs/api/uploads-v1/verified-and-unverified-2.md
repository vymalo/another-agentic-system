# A2A extension: uploads (v1): Verified and unverified, part 2

Part 2 of [A2A extension: uploads (v1): Verified and unverified](verified-and-unverified.md).

`nosniff`, the sandbox policy and `no-referrer` are on every answer, once, with no `Server`. No `Via` (the proxy's own 413 and 502 included, since the review; not the 400 and the `OPTIONS *` that Go's server answers before Caddy). A preflight of a listed origin is answered by the proxy and carries no `PUT`, another origin gets no CORS header. A path outside the key prefix (a listing with a valid signature, another bucket, `//`, `/../`, the admin paths) is a 404. An unsigned query, an S3 subresource (RustFS ignores `?uploads=` and `?tagging=` on a signed `GET` and serves the object), a header-signed request. `DELETE`, `POST` and `PATCH` (even with a valid presigned `DELETE` URL) are refused; a `PUT` is a 405 with uploads off. A body over `artifacts.upload.maxBytes` is a 413 (with a length and chunked), stored nowhere; a path with a `%` (`%2F`, `%61`, `%2e%2e`) is a 404. A member of the query repeated is refused by RustFS; and the proxy's logs hold no signature, access-key id, query string or `Referer`, errors included.

Next: [part 3](verified-and-unverified-3.md).
