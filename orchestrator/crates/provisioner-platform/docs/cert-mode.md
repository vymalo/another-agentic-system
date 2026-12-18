# Certificate mode

Built with `PlatformConfig::with_client_certificate(url, certificates)` over a [`PlatformClientCertificates`](../../ports/src/platform_credentials.rs) (the orchestrator's workload certificate, [`orch-platform-credentials-openbao`](../../platform-credentials-openbao/README.md), [ADR 0110](../../../../docs/architecture/09-architecture-decisions.md)).

- It asks `current()` first at every request and sends nothing if that errors, or if the certificate's `not_after` is at or before now. `Refused` stays `Refused`; anything else is `Unavailable`; no connection is opened.
- "Now" is `PlatformConfig.clock` (`with_clock`, the system clock by default): the same clock the certificate source uses (`OpenBaoClientCertificates::new`), so the two cannot disagree. A test gives one `FixedClock` to both.
- It presents the chain on the TLS connection and sends no `Authorization` header.
- It keeps one `reqwest::Client` per certificate serial and builds a new one (a new pool, a new handshake) exactly when the serial changes. Redirect and proxy settings equal bearer mode's (the identity goes to the configured URL only).
- It needs an `https` URL (`BuildError::CertificateNeedsHttps`).
