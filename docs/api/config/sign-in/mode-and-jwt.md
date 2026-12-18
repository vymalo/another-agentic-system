# Every key: auth mode and JWT

| Key | Type, default | Meaning |
|---|---|---|
| `auth.devUser` | an e-mail, none; development only (warns); only with `auth.mode: proxy_header`. Replaces `AUTH_DEV_USER` | a fixed user |
| `auth.mode` | `proxy_header` \| `jwt` \| `jwt_or_proxy_header` \| `internal` \| `edge` \| `jwt_or_edge`; `proxy_header` | how a request says who sent it ([modes](modes.md)). A mode whose Cargo feature (`auth-jwt`, `auth-header`) is not in the build is refused (78) |
