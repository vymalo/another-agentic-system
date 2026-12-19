# Uploads: verified and unverified

Part of [uploads (v1)](../uploads-v1.md).

**Unverified:**

- AWS S3 itself, Traefik in front (timeouts, access log), the `NetworkPolicy` under netcup's CNI, and the orchestrator's own presigner through the proxy.
- A browser following the redirect with `DPoP` (A3), and the desktop app (`tauri://localhost`), whose origin a cross-origin redirect may taint to `null`.
- That `object_store`'s `Signer` is read the same by every S3-compatible server, and a signer that signs `content-length`.
- The adam-rs client side beyond the one file of `cargo xtask ci upload-e2e`, and its first CI run (until it is green, treat that scenario as unrun).


Verified: [RustFS and the files host](verified-rustfs.md). [What the build relies on](relies-on-checksum.md).
