# A2A extension: uploads (v1): 4. The artifact that names the upload, part 10

Part 10 of [A2A extension: uploads (v1): 4. The artifact that names the upload](4-the-artifact-that-names-the-upload.md).

- The bucket is reached through the public files host, so what sits in front of RustFS limits what reaches it. The chart's Caddy proxy (`rustfs.ingress`, step 6c) routes only `/<bucket>/[<prefix>/]threads/<uuid>/<sha256>`. The path is decoded once and not cleaned, and a path with any `%` in it is refused. Only `GET`, `HEAD` and `OPTIONS` (and `PUT` only while `artifacts.upload` is on), only a query with a signature. Nothing but the members the presigner writes, and never an `Authorization` header or the forwarding headers a hop adds. A `PUT` is held to `artifacts.upload.maxBytes` as far as a proxy can. A *declared* length over it is a 413 before anything reaches RustFS. A *chunked* body over it is cut after at most `maxBytes` has reached RustFS. A `GET` or `HEAD` body is cut at one byte ([ADR 0058](../../architecture/09-architecture-decisions.md), A5 and the 6c amendment; the chart's section is [The files host](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-files-host-adr-0058)).

Next: [part 11](4-the-artifact-that-names-the-upload-11.md).
