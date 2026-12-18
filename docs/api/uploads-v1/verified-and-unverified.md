# A2A extension: uploads (v1): Verified and unverified

This page is part of [A2A extension: uploads (v1)](../uploads-v1.md).

## Verified and unverified

### 2026-10-14, the files host (step 6c, a proxy in front of a local RustFS)

*Verified 2026-10-14 by `deploy/chart/tests/files-host-proof.sh`, 139 checks. It ran the Caddyfile the chart renders, in the chart's pinned Caddy image, in front of RustFS 1.0.1-preview.17. `curl` sent the public `Host` and Traefik's forwarding headers, with URLs signed for the public name by a script of the same algorithm as `object_store`'s. That script was checked against three of `object_store` 0.14.2's own test vectors: AWS's documented example, a signed `content-type` header, and signed query members. It was not the orchestrator's presigner, not Traefik and not a browser.* A presigned `PUT` signed for the public Host. With the four headers of the slot, is stored through the proxy, and a presigned `GET` returns the bytes with the signed `response-*` overrides. The `Host` reaches RustFS as it came, port included, and RustFS refuses another one;

Next: [part 2](verified-and-unverified-2.md).
