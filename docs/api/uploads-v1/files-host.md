# Uploads: the files host

Part of [security](security.md).

The bucket is reached through the public files host, so what sits in front of RustFS limits what reaches it. The chart's Caddy proxy (`rustfs.ingress`, step 6c; off by default; [the files host](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-files-host-adr-0058)) routes:

- only `/<bucket>/[<prefix>/]threads/<uuid>/<sha256>`: the path decoded once, not cleaned, and any path with a `%` refused.
- only `GET`, `HEAD`, `OPTIONS`, and `PUT` only while `artifacts.upload` is on.
- only a query with a signature and nothing but the members the presigner writes.
- never an `Authorization` header or the forwarding headers a hop adds.

A `PUT` is held to `artifacts.upload.maxBytes` as far as a proxy can ([ADR 0058](../../architecture/09-architecture-decisions.md), A5 and the 6c amendment):

- a declared length over it is 413 before anything reaches RustFS.
- a chunked body over it is cut after at most `maxBytes` has reached RustFS.
- a `GET` or `HEAD` body is cut at one byte.

A deployment that reaches the bucket another way (its own `artifacts.s3.publicEndpoint`) must put the same limits there.
