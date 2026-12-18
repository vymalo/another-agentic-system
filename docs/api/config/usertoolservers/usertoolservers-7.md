# The orchestrator's configuration file: userToolServers (7 of 15)

[All parts](../usertoolservers.md)

**userToolServers.oauth.callbackUrl (more):** `server.publicUrl` and `/api/user-tool-servers/oauth/callback`. **Its path must be exactly `/api/user-tool-servers/oauth/callback`**, the only path the router serves the callback at. It matches exactly: no trailing slash, no case folding, no decoded `%2F`. The key moves the origin and never the path. A file that names another path does not start (78), and the error names the path that is served. **Required while credentials are kept** (`enabled` and a `secrets` section). The file must give this key or `server.publicUrl`. The one it gives must be an address OAuth takes. A `publicUrl` of `http://localhost:3000` is not, and the error names `server.publicUrl`. A process that has neither does not start (78). **The edge must let `GET` of its path through to the orchestrator with no sign-in** (see below)
