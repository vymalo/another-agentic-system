# What the chart does behind an external edge

Part of the [chart](../README.md), after [the setup](external-edge.md).

- Serves the web's `/config.json` from the ConfigMap `<release>-web-config`: `apiOrigin`, `issuer` (`auth.issuer`), `clientId` and `scope` (`auth.browser`), `signIn: redirect`.
- Adds the API's origin to the web's content security policy (`WEB_CSP_CONNECT_SRC`, beside the issuer's origin).
- Writes no `auth.dpop` and no `auth.browser` into the orchestrator's file: the external edge verifies the proofs, and the orchestrator refuses a DPoP request. So `orchestrator.replicas` may exceed one.
- Renders the web's NetworkPolicy with `networkPolicy.webCallers` as its only peers.

## What you provide

- The edge routes `/rpc`, `/public/rpc` and `/api` to the orchestrator and answers CORS for the web's host. It need not pass any request without a credential.
- A web image that reads `issuer` and `scope` from `/config.json` (0.31.0 or later).
- A public client (`auth.browser.clientId`) with redirect URI `https://<host>/auth/callback`, and CORS for the web's host.

[`_validate.tpl`](../templates/_validate.tpl) refuses a `web.apiOrigin` that is not an https origin in normal form, and one with this chart's edge on, without `auth.browser.enabled`, with a token mode (`auth.mode: jwt`), or with the web off. With policies on, `web.apiOrigin` needs `networkPolicy.webCallers` and the reverse; with the edge off and no `web.apiOrigin`, the web's policy admits no pod. [`tests/web-external-edge.values.yaml`](../tests/web-external-edge.values.yaml) is the asserted shape.
