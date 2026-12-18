# The orchestrator's configuration file: sharing (4 of 14)

[All parts](../sharing.md)

The limits are per process unless `backend` is `postgres`, and the numbers are the ADR's starting points, *unverified* under load. **`mode: public` has the
limiter always**, and the keys above only tune it. The binary puts every public route behind it. A composition of `orch-api` that builds
none (`ApiConfig::public_limits: None`) serves the public routes as the one 404. `ApiConfig::check` refuses it when the cap is
`public`, and the binary maps that to exit 78. So the code enforces the order the owner asked for: the limit before `public`. `sharing.secret` is one of the **fourteen** secrets of the contract (with
`sharing.previousSecret`). `server.publicUrl` is the address a link is shown under (`<publicUrl>/s/<token>`); without it a link is
the path `/s/<token>`. The cap is **not** in [`GET /api/config`](../every-key-continued-3/get-apiconfig.md#get-apiconfig), whose body is `{ui, search}`. The web learns it per
person from `GET /api/me` (`sharing`, the cap when the person's roles hold `thread.share`, else `disabled`).
