# The orchestrator's configuration file: toolServers (15 of 15)

[All parts](../toolservers.md)

- **A worked example** is the dev stack (S16): [`dev/orchestrator.yaml`](../../../../dev/orchestrator.yaml) runs `jwt` against a mock issuer
  (`issuer: http://mock-oidc:8080`, `audiences: [dev-chat]`, `rolesClaim: roles`, `server.environment: development` because the issuer is plain http) behind a
  real oauth2-proxy, with the roles `user`, `admin` and `chat-only` ([`dev/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#sign-in-a-mock-issuer-and-oauth2-proxy)).
