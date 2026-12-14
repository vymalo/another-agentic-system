# orch-push-webpush

`PushSender` over Web Push: the request of RFC 8030, the encryption of RFC 8291 and the identification of RFC 8292.
It serves two channels with one wire: `Channel::WebPush` (a browser's push service) and `Channel::UnifiedPush` (a
distributor's endpoint).

## Where it sits

An **adapter** of the `PushSender` port in [`orch-ports`](../ports/README.md)
([ADR 0077](../../../docs/architecture/09-architecture-decisions.md), slice N4 of
[issue 384](https://github.com/vymalo/another-agentic-system/issues/384)). The contract is
[`notifications-v1.md`](../../../docs/api/notifications-v1.md). The binary ([`orchestrator`](../../bin/orchestrator/README.md))
has the Cargo feature `push-webpush`, **on by default**. The binary builds a `WebPushSender` when the `push` section of the
configuration is set, and the dispatcher and the test push send through it.

## API at a glance

| Item | What |
|---|---|
| `WebPushSender::new(Vapid, EgressPolicy) -> Result<WebPushSender, BuildError>` | A sender that identifies itself with the VAPID key and connects only where the egress guard ([ADR 0046](../../../docs/architecture/09-architecture-decisions.md)) lets it. Cheap to clone. Installs the `rustls` crypto provider if none is installed |
| `Vapid::from_private_key(base64url, subject)`, `Vapid::generate(subject)` | The application server's key (ECDSA P-256, 32 octets) and its contact URI (`mailto:` or `https:`). `public_key()` is what `GET /api/config` gives the browser as `vapidPublicKey`. `Debug` shows nothing; the key is wiped when dropped |
| `impl PushSender for WebPushSender` | `serves` is true for `WebPush` and `UnifiedPush`. `send` reads the keys, judges the endpoint, encrypts, `POST`s and reads the status (the table in the crate's docs) |
| `payload(&Push) -> Vec<u8>` | The plaintext: `{"v":1,"id","kind","thread","count"}`. A test push has no `thread` |
| `encrypt`, `encrypt_with`, `Recipient` | RFC 8291 encryption. `encrypt_with` takes the sender's key and the salt, for the RFC's own example |
| `topic(auth, thread, class)` | The `Topic` header, keyed with the device's authentication secret |
| feature `testkit` | `WebPushSender::with_test_origin` (send to a mock on a plain-HTTP local port) and `device::decrypt` (the user agent's side). Off in every binary |

## What is chosen here

`Urgency` is `high` for `needs_you` and `normal` for the rest. The `Topic` is 24 octets of an HKDF output over the
thread and the class. Its key is the device's authentication secret, so a push service cannot read a thread from it or
link two devices. The plaintext is padded to a multiple of 256 octets, which RFC 8188 allows after the delimiter. So the
length does not tell a `needs_you` from a `done`. A token lives 12 hours (RFC 8292 allows 24).

## Dependencies

`p256` 0.14 and `hkdf` 0.13 (RustCrypto) do ECDH, ECDSA and HKDF, on `sha2` 0.11, which `p256` already needs. The crate
also uses `aes-gcm` (the sealed secrets' cipher), `reqwest` with rustls on aws-lc-rs and `getrandom`. That rustls is the
one TLS backend of the process.
`hkdf` is the only crate the lock file gains. All are `MIT OR Apache-2.0`, which `deny.toml` allows.

## Tests

- `tests/rfc8291.rs`: RFC 8291's example (section 5, Appendix A) encrypts to the RFC's bytes and decrypts to its
  plaintext. The RFC's keys are *test-only*.
- `tests/conformance.rs`: `push_sender_conformance!` against a mock push service in the process. The mock checks the
  VAPID signature and claims, the headers and the encryption of every push it accepts. It opens each one as a device would.
- `tests/unifiedpush.rs`: slice N6's test half. Endpoints shaped as a UnifiedPush distributor's (an ntfy-style `up…` path,
  a self-hosted origin with a port) get the same push as a browser's. The VAPID audience is that origin with its port.
  A `404` or `410` drops the device, a `429` retries with its delay, and the guard refuses a private address. The mock
  stands in for the distributor, so no real one is needed.
- `tests/wire.rs`: the headers, the topic, every status, the egress refusals, and that nothing printed holds a key, an
  endpoint or a payload.

## Verified and unverified (2026-12-11)

*Verified 2026-12-11* by reading the RFC texts at rfc-editor.org. They are RFC 8291 sections 3.3 to 5 with Appendix A,
RFC 8292 sections 2 and 3, and RFC 8030 sections 5.2 to 5.4. The RFC's example request says
`Content-Length: 145`, but the body it prints is 144 octets; the test asserts 144.

*Unverified*: what a vendor's push service answers beyond the RFCs' `201`, `404`, `410`, `413` and `429`. Also
unverified: whether Web Push works in the desktop application's webview.

## See also

[`orch-ports`](../ports/README.md), [`notifications-v1.md`](../../../docs/api/notifications-v1.md).
