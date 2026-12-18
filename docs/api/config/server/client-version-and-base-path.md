# Every key: client version and base path

| Key | Type, default | Meaning |
|---|---|---|
| `server.minClientVersion` | one to four dotted decimal numbers of at most nine digits (`1.4.0`); none | The lowest application version served ([client version](../../client-version.md)). A resource API request whose `X-Client-Version` is lower, unreadable or missing gets problem `client_update_required` (426). Health, public-share and OAuth routes are not asked |
| `server.basePath` | `/` or a path such as `/chat`: segments of letters, digits, `-`, `.`, `_`, `~`, none `.` or `..`, no trailing slash, at most 256 bytes; `/` | Every route is served under it, so several services can share a host ([the base path](base-path.md)). A bad value stops the process (78). No variable |
