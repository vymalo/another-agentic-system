# The orchestrator's configuration file: sharing (4 of 14)

[All parts](../sharing.md)

The limits are per process unless `backend` is `postgres`, and the numbers are the ADR's starting points, *unverified* under load. **`mode: public` has the
limiter always** (the keys above only tune it): the public routes are mounted behind it in every composition this binary makes, and
a composition of `orch-api` that builds none (`ApiConfig::public_limits: None`) serves the public routes as the one 404 and is
refused by `ApiConfig::check` when the cap is `public` (the binary maps that to exit 78): the order the owner asked for, the limit
before `public`, is enforced by the code. `sharing.secret` is one of the **fourteen** secrets of the contract (with
`sharing.previousSecret`). `server.publicUrl` is the address a link is shown under (`<publicUrl>/s/<token>`); without it a link is
the path `/s/<token>`. The cap is **not** in [`GET /api/config`](../every-key-continued-3/get-apiconfig.md#get-apiconfig) (its body is `{ui, search}`): the web learns it per
person from `GET /api/me` (`sharing`, the cap when the person's roles hold `thread.share`, else `disabled`).
