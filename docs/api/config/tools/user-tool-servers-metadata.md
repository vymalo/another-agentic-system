# userToolServers: the client metadata document

The orchestrator serves the document at the path of `clientMetadataUrl`, `GET`, outside sign-in, while credentials are kept. Its `redirect_uris` is the callback and nothing else ([ADR 0047](../../../architecture/09-architecture-decisions.md)). The file is refused when the URL is **not on the origin of the callback**. It is also refused when its path is under a path served at that origin:

- the orchestrator and oauth2-proxy serve `/api`, `/agui`, `/mcp`, `/thread-tools`, `/webhooks`, `/healthz`, `/readyz`, `/metrics`, `/oauth2`;
- the edge serves `/edge-healthz`, `/.well-known` and `/v1` (the Platform API);
- the web serves `/admin`, `/config.json`, `/s`, `/auth`, `/signed-in`, `/threads`, `/usage`, `/tools`, `/prompts`, `/_next`, `/_not-found`, `/brand`, `/404.html`, `/index.html`, `/favicon.ico`, `/icon.svg`, `/apple-icon.png`, `/manifest.webmanifest`.

A test reads the charts' and dev stack's Caddyfiles and the web's routes and fails when one is missing from the list. Pick a path such as `/oauth/client-metadata.json` and have the edge send that exact path to the orchestrator.
