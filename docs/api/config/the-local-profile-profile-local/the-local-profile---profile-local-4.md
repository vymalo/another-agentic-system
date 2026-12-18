# The orchestrator's configuration file: The local profile (--profile local) (4 of 4)

[All parts](../the-local-profile-profile-local.md)

- **The API refuses a request whose `Host` is not its own** — `127.0.0.1:<port>`, `[::1]:<port>`, `localhost:<port>`, the
  address the process was bound to among them — with `421 host_not_allowed`, before CORS, before identity and before any
  route. A browser on the same machine reaches `127.0.0.1` from a page of a foreign origin through **DNS rebinding**, and
  the `Host` is the one thing such a page cannot forge. The rule sees the **bind**, not what forwards to it: **a proxy in
  front of the loopback makes the API public**, and nothing in this file stops it.

- **A file that lists `auth.roles` must name one of them in `auth.defaultRole`**: the one local user has no token and so
  no token's roles, and a file that lists roles without a default leaves them with none — every route but `/api/me` a
  403. The file is refused naming both keys.
