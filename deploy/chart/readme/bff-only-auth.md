# The BFF's token, and what the render refuses

Part of the [chart](../README.md), after [the BFF-only shape](bff-only.md).

`auth` is the BFF's own token: `userClaim: sub`, `audiences: [orchestrator]` (the audience the deployment's identity provider issues for this API), and `rolesClaim` as before (`agentic_roles`). The person is the token's subject; the rules are those of ADR 0033, amended 2026-11-24 for this case. The `orchestrator` audience is the identity provider's to issue (card F9); the chart only names it.

[`_validate.tpl`](../templates/_validate.tpl) refuses, by name:

- with the edge off: `ingress.enabled`, an `oauth2Proxy.sessionStore` other than `cookie`, `networkPolicy.enabled` with no `networkPolicy.bff`, and `auth.browser.enabled` unless you set `web.apiOrigin` ([external edge](external-edge.md));
- with the web off: `mobileAppLinks.enabled`.

An orchestrator that no pod may call is broken, not quiet. [`tests/bff-only.values.yaml`](../tests/bff-only.values.yaml) is the shape `cargo xtask chart render-check` asserts (the absences, the single peer, the rendered `auth.jwt`) and that `deploy.yml` has the pinned image read with `--print-config`.
