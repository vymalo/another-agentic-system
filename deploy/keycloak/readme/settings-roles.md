# What each setting is for, roles

Part of the [Keycloak README](../README.md), after [the client](settings.md).

2. **Client roles** `user` and `admin`. `user` lets a person in (`--allowed-role=another-agentic:user`, `auth.roles.user`); `admin` is operational and **reads nobody's thread**. A person with neither is refused (`defaultRole` is `null`). **One role per coder**, named like its agent: the chart's `auth.roles` gives each `agents: [<coder>]`, and a person reaches a coder holding its role **beside `user`** (roles are unioned; `user` alone names only `chat` and `researcher`). A role `auth.roles` does not name grants nothing. A third coder is a third role here and in the values ([several coders](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#several-coders-one-per-github-owner)).
