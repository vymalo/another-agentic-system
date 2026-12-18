# API: errors, who must sign, JCS

| Item | What |
|---|---|
| `MAX_BINDING_LEN` | 1,024 bytes of preimage forwarded (the gateway refuses more); a caller finding a longer one refuses the request and sends no envelope |
| `PresenceError::{Missing, Malformed, Mismatch, Unbound, Expired, Ahead}` | `.code()` is `prompt_signature_invalid` (`prompt_signature_expired` for `Expired`); `.client_reason()` is `invalid` or `expired`; `.log_reason()` names the case for the log only. `Unbound`: a request with nothing to bind. No variant holds a request value |
| `requires_signature(&[String], Option<&str>)` | who must sign, from `auth.signingClients` and the token's client: an empty list asks nobody; `None` (proxy header, an MCP static token) is never a signing client; `Some("")` (token with no client) is one; another id only when the list names it exactly |
| `canonical`, `hash_of`, `props_hash`, `sha256` | RFC 8785 (members by UTF-16 code units, §3.2.2.2 escapes, ECMAScript numbers) and its SHA-256; `props_hash` of none is the hash of `{}` |
