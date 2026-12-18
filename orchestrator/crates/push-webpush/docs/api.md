# API at a glance

| Item | What |
|---|---|
| `WebPushSender::new(Vapid, EgressPolicy) -> Result<_, BuildError>` | identifies itself with the VAPID key and connects only where the egress guard ([ADR 0046](../../../../docs/architecture/09-architecture-decisions.md)) lets it. Cheap to clone. Installs the `rustls` provider if none |
| `Vapid::from_private_key(base64url, subject)`, `Vapid::generate(subject)` | the application server's key (ECDSA P-256, 32 octets) and contact URI (`mailto:` or `https:`). `public_key()` is `vapidPublicKey` in `GET /api/config`. `Debug` shows nothing; the key is wiped on drop |
| `impl PushSender` | `serves` is true for `WebPush` and `UnifiedPush`. `send` reads the keys, judges the endpoint, encrypts, `POST`s and reads the status |
| `payload(&Push)` | `{"v":1,"id","kind","thread","count"}`; a test push has no `thread` |
| `encrypt`, `encrypt_with`, `Recipient` | RFC 8291 encryption; `encrypt_with` takes the sender's key and salt, for the RFC's example |
| `topic(auth, thread, class)` | the `Topic` header, keyed with the device's authentication secret |
| feature `testkit` | `WebPushSender::with_test_origin` (a mock on a plain-HTTP local port), `device::decrypt` (the user agent's side). Off in every binary |
