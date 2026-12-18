# The orchestrator's configuration file: Every key (15 of 15)

[All parts](../every-key.md)

- The links the orchestrator hands out start with it:
  - the `Location` of a fork, a child session and an attachment;
  - an attachment's `url`;
  - the `href` of a kept file in the AG-UI frames.
- The default catalogue entry is `<origin>/chat/api`, and the catalogue's own URL is
  `<origin>/chat/.well-known/api-catalog`. Its `status` link stays `<origin>/healthz`. The orchestrator keeps an anchor or a
  link you write in `catalog` as you wrote it.
- `userToolServers.oauth.callbackUrl` must have the path `/chat/api/user-tool-servers/oauth/callback`. The default
  callback is `server.publicUrl` and that path.
- `userToolServers.oauth.clientMetadataUrl` must have a path under `/chat`. What follows `/chat` keeps the reserved
  paths of the key.
- `threadTools.url` is the address agents call. Include the base path in it when agents reach the orchestrator
  directly, such as `http://orchestrator:8080/chat`. With `server.agentListener` the agents call that listener, which
  serves at the root: `http://orchestrator:8082`, with no base path.

The web of this repository calls `/api` and `/agui` at the root. It does not follow a base path, so set one only where a
gateway or a BFF is the caller. The Helm chart refuses a base path other than `/` while its edge is on.
