# A2A extension: uploads (v1): Verified and unverified, part 3

Part 3 of [A2A extension: uploads (v1): Verified and unverified](verified-and-unverified.md).

*Verified 2026-10-14 by `deploy/chart/tests/files-host-ci.sh`, 447 checks in CI. It runs the same Caddyfile in front of a stub upstream that logs what reaches it.* An `OPTIONS` never reaches the upstream in any shape. A `PUT` that declares a length over `artifacts.upload.maxBytes` is a 413. Nothing reaches the upstream, with or without `Expect: 100-continue`; a chunked one is cut and **at most `maxBytes` reached it**. A `GET` or `HEAD` body is cut at one byte; the security headers are on the 413 and the 502 too. *Unverified:* Traefik in front (its timeouts and access log), the `NetworkPolicy` under netcup's CNI, the orchestrator's own presigner through the proxy, a browser. The desktop app (`tauri://localhost`) through the redirect of `downloads: redirect`. Whose origin a cross-origin redirect can taint to `null` (per Fetch, read not run), which the proxy never answers.

Next: [2026-10-14, the downloads' redirect (step 6b, RustFS run locally)](verified-and-unverified-4.md).
