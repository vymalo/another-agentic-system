# What it does

- `HeaderAuth::new()` reads `Credentials::identity_header` (`X-Auth-Request-Email`) and nothing else, never the bearer token. A value that is an e-mail address (non-empty, with an `@`, after trimming) is the user, lower-cased by `UserId::new`. The `Principal` has that e-mail, no name, no roles, no client. `subject: None` (a header names none, so no prompt statement is attested rather than naming the e-mail).
- A header that is present and not an address is `AuthError::Invalid`, even with a development user configured.
- No header: the development user (`HeaderAuth::with_dev_user`, `auth.devUser` / `AUTH_DEV_USER`) if any, else `AuthError::Missing` (fail closed). The dev user exists only in `proxy_header` mode; the configuration refuses it with `jwt` and `jwt_or_proxy_header`.

**The header is trustworthy only behind a proxy that strips the copies a client sends.** It cannot tell the difference, so a deployment runs `jwt` and keeps this for one local user and the one release of migration.

**Tests:** `tests/conformance.rs` runs `orch_ports::authenticator_conformance!` through an `AuthFixture`, plus the normalised e-mail with no roles. The dev user serves only a request without the header, a garbled header is refused beside it. A bearer is not read. The JWT adapter is [`orch-auth-jwt`](../../auth-jwt/README.md).
