# API at a glance

| Item | What |
|---|---|
| `generic::routes::<P>(Arc<App<P>>, GenericConfig) -> SurfaceRoutes` | `POST /webhooks/ci` as a machine route: outside the identity layer and the request timeout, behind its own guard |
| `github::routes::<P>(Arc<App<P>>, GithubConfig) -> SurfaceRoutes` | `POST /webhooks/github`, the same way |
| `GithubConfig { secrets, max_age, read_timeout }` | secrets; the oldest signed date of an event (default 86400 s); how long a request may take to arrive (10 s) |
| `GenericConfig { secrets, max_skew, read_timeout }` | secrets; the accepted difference between timestamp and clock (300 s); read timeout (10 s) |
| `Secrets::parse("a,b")`, `Secrets::new(..)`, `MAX_SECRETS` (2), `MIN_SECRET_BYTES` (32), `SecretsError` | one or two secrets (rotation), each trimmed, at least 32 bytes. `Debug` shows the count, never a value; an empty, blank, short or third secret is an error carrying no secret |
| `signature::sign_generic(secret, timestamp, body)`, `sign_github(secret, body)` | the sender's side, for tests and tools: `sha256=` and the lowercase hex HMAC-SHA-256 of `"<timestamp>.<body>"` (generic) or the body (GitHub) |
| constants | `generic::PATH`, `MAX_BODY_BYTES` (256 KiB), `MAX_SUMMARY_BYTES` (16 KiB), `MAX_NAME_BYTES` (256), `SOURCE`; `github::PATH`, `MAX_BODY_BYTES` (5 MiB), `DEFAULT_MAX_AGE_SECS` (86400), `SOURCE`; the header names |
