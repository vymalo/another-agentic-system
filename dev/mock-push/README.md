# The mock push service and the notification scenario

`cargo xtask dev e2e notify` proves a push notification from the log of a thread to a device, on the local stack. It is one of the scenarios of `cargo xtask dev e2e-all` (`notify`).

The stack has a push service of its own, `mock-push` ([`server.mjs`](server.mjs), no dependencies). It speaks https, with a throwaway CA that `mock-push-init` makes into a volume. The orchestrator trusts that CA and no other root (`SSL_CERT_FILE` in `compose.yaml`). For every push it checks three things. The VAPID token: the signature, the audience, the expiry and the key. The headers: `Content-Encoding`, `TTL`, `Urgency` and `Topic`. The `aes128gcm` body. For a device the scenario registers with it, it decrypts the body with the device's test keypair. It records what it got, and the scenario reads that at `GET /__admin/deliveries`.

It also plays the operator's sign-up hook ([`first-run-hook.mjs`](first-run-hook.mjs)), because the orchestrator asks a hook over https only. `cargo xtask dev e2e signup` sets what it answers. [The contract](../../docs/api/signup-hook.md) says what it checks.

Continued: [README-2](README-2.md).
