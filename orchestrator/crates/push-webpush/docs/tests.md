# Tests, and what is verified

- `tests/rfc8291.rs`: RFC 8291's example (section 5, Appendix A) encrypts to the RFC's bytes and decrypts to its plaintext. The RFC's keys are test-only.
- `tests/conformance.rs`: `push_sender_conformance!` runs against an in-process mock push service. The mock checks the VAPID signature and claims, the headers and the encryption of every push, and opens each push as a device would.
- `tests/unifiedpush.rs` (slice N6): endpoints shaped like a UnifiedPush distributor's get the same push as a browser's. Examples are an ntfy-style `up…` path or a self-hosted origin with a port. The VAPID audience is that origin with its port. A `404` or `410` drops the device, a `429` retries with its delay, and the guard refuses a private address.
- `tests/wire.rs`: headers, topic, every status and the egress refusals. Nothing printed holds a key, endpoint or payload.

## Verified and unverified (2026-12-11)

Verified by reading the RFC texts at rfc-editor.org. They are RFC 8291 sections 3.3 to 5 with Appendix A, RFC 8292 sections 2 and 3, and RFC 8030 sections 5.2 to 5.4. The RFC's example request says `Content-Length: 145` but prints a 144-octet body, and the test asserts 144.

Unverified: what a vendor's push service answers beyond `201`, `404`, `410`, `413` and `429`, and whether Web Push works in the desktop application's webview.
