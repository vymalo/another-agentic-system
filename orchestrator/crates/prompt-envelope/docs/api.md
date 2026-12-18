# API at a glance

| Item | What |
|---|---|
| `Received { thread, agent, msg, content, forwarded_props }` | the message as the route received it: `agent` as sent and percent-decoded once, `content` exactly as received, `forwarded_props` `None` (or JSON `null`) when absent |
| `Binding::of(&Received)` | the CBOR array whose hash is `p`: `.p()` the 32-byte hash, `.as_bytes()` the preimage, `.to_b64u()` the base64url form the `prompt-statement/v1` entry carries; `Binding::from_bytes` takes one back. `Debug` shows the length |
| `check_presence(Option<&str>, &Received, now)` | the intake check: the envelope is present, at most `MAX_ENVELOPE_LEN` bytes, an untagged `COSE_Sign1` of the platform's profile; `iat` at most `MAX_AGE_SECS` (300) old and `MAX_AHEAD_SECS` (60) ahead; its `p` equals the binding's. Returns `Checked { envelope, binding }` (the received `&str` itself, never re-encoded) or a `PresenceError`. `Debug` shows lengths, never the envelope |

Errors, who must sign, JCS: [more](api-more.md).
