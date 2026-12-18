# Tests, and what is verified

- **`tests/rfc8291.rs`:** RFC 8291's example (section 5, Appendix A) encrypts to the RFC's bytes and decrypts to its plaintext. The RFC's keys are test-only.
- **`tests/conformance.rs`:** `push_sender_conformance!` against an in-process mock push service that checks the VAPID signature and claims, the headers and the encryption of every push, and opens each as a device would.
- **`tests/unifiedpush.rs`** (slice N6): endpoints shaped as a UnifiedPush distributor's (an ntfy-style `up…` path, a self-hosted origin with a port) get the same push as a browser's; the VAPID audience is that origin with its port; `404` or `410` drops the device, `429` retries with its delay, the guard refuses a private address. The mock stands in for the distributor.
- **`tests/wire.rs`:** headers, topic, every status, the egress refusals, and that nothing printed holds a key, endpoint or payload.

## Verified and unverified (2026-12-11)

Verified by reading the RFC texts at rfc-editor.org: RFC 8291 sections 3.3 to 5 with Appendix A, RFC 8292 sections 2 and 3, RFC 8030 sections 5.2 to 5.4. The RFC's example request says `Content-Length: 145` but prints a 144-octet body; the test asserts 144.

Unverified: what a vendor's push service answers beyond `201`, `404`, `410`, `413`, `429`; whether Web Push works in the desktop application's webview.
