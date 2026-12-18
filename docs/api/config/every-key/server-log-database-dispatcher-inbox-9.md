# The orchestrator's configuration file: Every key (10 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `server.internal.meter` | **secret**, at least 32 bytes, not another caller's token; none | — | now; [ADR 0108](../../../architecture/09-architecture-decisions.md), card ANR-1099. The operator's pod-minute meter's bearer on the run routes: the one caller of `GET /internal/runs/{run}/account`. **Refused (exit 78 naming this key) unless `auth.mode` is `jwt` and `auth.jwt.userClaim` is `sub`**: the meter is answered the person's `UserId` under the identity provider's `sub` (trimmed and lower-cased), never an e-mail address. Absent: nobody may ask |
| `server.environment` | `development` \| `production`, `development` | — (plan 10 §3.4 called it `ORCH_ENV`; it is a key, not a variable) | now. A `production` process refuses `auth.mode: proxy_header`, and an `http://` `auth.jwt.issuer`, or a `jwksUrl` over `http://` that is not a cluster-local name ([Authentication](../toolservers/authentication.md#authentication)) |
| `log.format` | `json` \| `text`, `json` | `LOG_FORMAT` | now |
