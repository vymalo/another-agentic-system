# Every key: auth.jwt and follow roles

| Key | Type, default | Meaning |
|---|---|---|
| `auth.jwt.issuer` | `http(s)` URL without credentials, query or fragment; required with a mode that reads tokens | `iss` must equal it exactly, as **one text** (a list that holds it is refused). Over plain `http` (development only; `production` refuses it) one startup warning: the keys travel in the clear |
| `auth.jwt.audiences` | list of at least one non-empty text; required with `issuer` | `aud` must hold one |
| `auth.jwt.jwksUrl` | `http(s)` URL without credentials, none | When set, no discovery is fetched (otherwise `<issuer>/.well-known/openid-configuration`) and `iss` is still compared with `issuer`, so keys can be read at the issuer's in-cluster Service. `production` takes `https://`, or `http://` to a cluster-local name (`<service>.<namespace>.svc`, `….svc.cluster.local`, at least two labels) or a loopback address |
| `auth.jwt.userClaim` | the claim whose value is the user; `email` | A deployment behind its own BFF, which presents the BFF's token, sets `sub` (and `audiences: [orchestrator]`). The value must be text that is not blank and has no control character (U+0000–U+001F, U+007F–U+009F), or the token is refused |
| `auth.jwt.rolesClaim` | a dotted path (`realm_access.roles`, `groups`), none (no roles) | read into `Principal.roles`, which `auth.roles` maps to permissions |
