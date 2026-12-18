# The orchestrator's configuration file: userToolServers (6 of 15)

[All parts](../usertoolservers.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
|  `userToolServers.oauth.callbackUrl` | an `https` URL with a host, at most 2 KiB, no user name, password, query or fragment; **outside production** also an `http` URL on the loopback address `127.0.0.1` or `[::1]` (not the name `localhost`, which a name server can point elsewhere: it is what `RedirectUri` of the broker takes). The address **the person's browser comes back to** after they authorize a server at its authorization server (the `redirect_uri` of the authorization). Default: | — | now (slice 4c)  |
