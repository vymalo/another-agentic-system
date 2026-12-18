# The orchestrator's configuration file: Every key (continued) (6 of 13)

[All parts](../every-key-continued.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `auth.jwt.issuer` | `http(s)` URL without credentials, query or fragment; required with a mode that reads tokens. `iss` must equal it exactly, as **one text** (a list that holds it is refused). Over plain `http` (development only; `production` refuses it) the process logs one warning at startup: the keys then travel in the clear | — | now; the warning and the one-text `iss` 2026-10-16 |
| `auth.jwt.audiences` | list of at least one non-empty text; required with `issuer` | — | now |
| `auth.jwt.jwksUrl` | `http(s)` URL without credentials, none (the keys are found from `<issuer>/.well-known/openid-configuration`). When set, no discovery is fetched and `iss` is still compared with `issuer`, so the keys can be read at the issuer's in-cluster Service while `issuer` stays its public name. `production` takes `https://`, or `http://` to a cluster-local name (`<service>.<namespace>.svc`, `….svc.cluster.local`, at least two labels) or a loopback address; any other plain-http host is refused | — | now; the cluster-local `http://` in production 2026-11-28 |
