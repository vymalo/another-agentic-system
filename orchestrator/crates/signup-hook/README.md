# orch-signup-hook

The operator's sign-up verification hook (issue #295, [the sign-up gate](../../../docs/api/signup.md)). When the gate admits a new person the application calls this crate once. One HTTPS `POST` to the operator's URL, signed with HMAC-SHA256, answered `allow` or `deny`. With `signup.mode: verify` it is called before a person's first run on an agent that needs a proof. Off unless `signup.hook` is written.

**It fails closed.** Only a 200 whose body says `allow` admits anyone. A timeout, refused connection, redirect, other status, or an answer that is too long or the wrong shape is a `HookError`. The caller refuses the sign-up with 503.

See: [API at a glance](docs/api.md).
