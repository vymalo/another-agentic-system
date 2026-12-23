# 2. Keycloak

Part of [Deploy to a cluster](../deploy.md). The chart signs people in with a confidential Keycloak client, `another-agentic`. The exports in `deploy/keycloak/` hold no secret, but the client export carries this repository's own host, so write yours into a copy first (ran):

```sh [terminal]
APP_HOST=agentic.example.com
jq --arg o "https://$APP_HOST" '.rootUrl = $o
  | .redirectUris = [$o + "/oauth2/callback"]
  | .webOrigins = [$o]
  | .attributes["post.logout.redirect.uris"] = $o + "/*"' \
  deploy/keycloak/client-another-agentic.json > my-client.json
```

Then in the realm's admin console. **Unverified**: no realm, and the labels are from memory. The unchanged exports imported into Keycloak 26.6.1 (*verified 2026-10-11*); your copy was not.

1. *Clients → Import client*: `my-client.json`.
2. *Realm settings → Action → Partial import*: `deploy/keycloak/roles-and-groups.json`, after step 1. You need only the role `user` and the group `agentic-testers`. But the import creates all of them, including two roles and two groups for this repository's own coders. With the values of [step 4](values.md) those roles grant nothing, and their groups also give `user`, so add nobody to them. It also creates [the dashboard's roles](../../../deploy/keycloak/readme/platform-roles.md), which the chat ignores.
3. Open the client, tab *Credentials*, and keep the client secret.
4. Create a user with an e-mail address, turn **Email verified** on, add them to `agentic-testers`. The orchestrator keys threads by that address and refuses an unverified one.

What each setting is for: [Keycloak README](../../../deploy/keycloak/readme/settings.md). Next: [the secrets](secrets.md).
