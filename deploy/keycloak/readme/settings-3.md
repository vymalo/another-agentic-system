# What each setting is for, groups and the CLI client

Part of the [Keycloak README](../README.md), after [the mappers](settings-2.md).

4. **Groups** `agentic-testers` (`user`), `agentic-admins` (`user`, `admin`), and per coder `agentic-coder-vymalo` (`user`, `coder-vymalo`), `agentic-coder-stephane`. A person is **invited by being added to a group**; one who may use a coder is in `agentic-testers` or that coder's group. **Every account needs *Email verified* on**: the orchestrator refuses `email_verified: false` (ADR 0033). Set it at creation, or require *Verify Email* if the realm's SMTP works (*unverified*; self-registration should be off).
5. **Client `another-agentic-cli`** (optional, for `dev/kc-token.sh`): public, *Device Authorization Grant* on, standard flow off. Its access token carries `aud: another-agentic`, `email`, `email_verified` and `agentic_roles`. A script so gets a real token per test user without a password grant. oauth2-proxy skips a bearer token that verifies (`--skip-jwt-bearer-tokens`). The orchestrator checks it again.

The user key is the **e-mail** (owner decision 4, 2026-10-02): an e-mail changed in Keycloak orphans a person's threads. Tell testers not to change it.
