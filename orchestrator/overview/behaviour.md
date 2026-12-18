# Behaviour worth knowing

- **Identity.** An `Authenticator` ([ADR 0033](../../docs/architecture/09-architecture-decisions.md)) is chosen by `auth.mode`.
  - Default `proxy_header`: the API trusts `X-Auth-Request-Email` and answers 401 without it, except on `/healthz` and `/readyz`. `AUTH_DEV_USER` supplies one only when set.
  - Trust the header only behind a proxy that strips client copies (oauth2-proxy). `server.environment: production` refuses it.
  - `auth.mode: jwt` checks the Bearer token against the issuer's JWKS: 401 with `WWW-Authenticate: Bearer`; 503 (and `/readyz`) while keys cannot be fetched.
- **`thread_state` events** are appended only when a thread enters `blocked`, `idle`, `done`, `failed` or `cancelled`. `queued` and `working` are implied by `user_message` and `agent_status`.
- **The inbox is for machine input only.**
  - A person's surface (the AG-UI run route) runs the transition inside the request and writes events and outbox row in one transaction.
  - `App::receive` stores a report (the same delivery id twice is one row). The `InboxWorker` applies it in the thread's own commit. A report no thread watches is parked until a watch starts.
  - A core `Schedule` is an inbox row due at the commit time plus its delay.
  - `POST /webhooks/ci` calls `receive` after it checks the signature.
- **Durability.** A delegation is an outbox row claimed under a lease. A worker that dies leaves the row to be re-claimed. `sent_at` tells the next worker to resume the agent's task (resubscribe, then poll), not send again.
