# The web client's steps

Part of the [Keycloak README](../README.md), after [the web client](web-client.md). The owner does these in the admin console of realm `vymalo` (labels from memory, *unverified*):

1. **Import the client:** *Clients → Import client* → [`client-another-agentic-web.json`](../client-another-agentic-web.json) → *Save*.
2. **Optional: shorten an offline token's life.** *Offline Session Idle* defaults to 30 days and *Max* to 60 days with the limit off; override per client in *Clients → another-agentic-web → Advanced → Advanced settings*, **Client Offline Session Idle** (and *Max*).
3. **Check people have the realm role `offline_access`** (a default role; *unverified* for `vymalo`); without it the token endpoint refuses the scope.
4. **Turn on the chart's `auth.browser.enabled: true`** in home-os.
5. **At least 12 hours later, turn on Revoke Refresh Token** (*Realm settings → Tokens*) with *Refresh Token Max Reuse* **0**: a refresh token, offline included, is good once, and a second use (a stolen copy) ends that client session for both holders. **This is realm-wide**, `another-agentic` (oauth2-proxy) included, and oauth2-proxy with a cookie session redeems the same refresh token repeatedly (`oauth2Proxy.sessionStore`): turned on while people still sign in through it, it signs them out. After step 4 nobody does, once their cookie has ended (`oauth2Proxy.cookieExpire`, 12 hours). Until step 5 the web works without protection against a reused token.
