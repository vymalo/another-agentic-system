# What the stamp gives

- `EdgeAuth::new()` reads `Credentials::edge`: `x-edge-verified`, `x-edge-sub`, `x-account-id`, `x-edge-device`, `x-edge-kind`, `x-edge-roles`. It never reads the bearer token or e-mail header.
- **A stamp is a header, so the network decides who may send one.** The authenticator cannot tell the edge from another caller. The network policy lets only the edge's pods reach the API listener; agents call their own listener (`server.agentListener`), which never reads a stamp. No stamp is `AuthError::Invalid`.
- The stamp must be whole: `x-edge-verified` is `1`; `x-edge-sub` is non-blank text, no control character, at most 255 bytes; `x-account-id`, when sent, is the same.
- The `Principal` is the person. `user` is the subject as `UserId::new` reads it (the owner key `auth.jwt.userClaim: sub` gives). `subject` is as sent, and `client_id` is `x-edge-kind`. `roles` are those of `x-edge-roles` when stamped (not yet), else empty, so `auth.defaultRole` applies. A missing kind, or one not of letters, digits, `.`, `_`, `-`, is `Some("")`, the fail-closed sentinel of a token with no client (ADR 0087). No e-mail, name or expiry. A stream's lifetime bounds it.

Next: [The edge client](edge-client.md).
