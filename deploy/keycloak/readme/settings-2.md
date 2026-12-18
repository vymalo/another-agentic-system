# What each setting is for, continued

Part of the [Keycloak README](../README.md), after [the roles](settings-roles.md).

3. **Two mappers on the client** (put on each client so the import has no extra object):
   - *Audience*: *Included Client Audience* `another-agentic`, in the ID and access tokens. The ID token's `aud` already holds the client id (OpenID Connect Core §2, *verified 2026-10-03*), which `auth.jwt.audiences` checks. The mapper gives a **CLI client's access token** it too.
   - *User Client Role*: client `another-agentic`, claim **`agentic_roles`**, multivalued, in the ID token, access token and userinfo. A flat claim keeps `auth.jwt.rolesClaim` free of the client id. Keycloak puts no `realm_access` or `resource_access` in the **ID token** by default and oauth2-proxy forwards the ID token. So this mapper carries the roles (*verified 2026-10-03*, a Keycloak 26.5.2 report; *unverified* for this realm's version).
   - Default scopes `email`, `profile`, `roles`, `web-origins` stay. oauth2-proxy's `--allowed-role` reads the client role from the access token's `resource_access`. The `roles` scope fills it (*verified 2026-10-03*, the [`keycloak_oidc` page](https://oauth2-proxy.github.io/oauth2-proxy/configuration/providers/keycloak_oidc)).

Next: [groups and the CLI client](settings-3.md).
