# another-agentic-system chart

The orchestration layer for a real deployment, on the `netcup-k8s` cluster. It holds the orchestrator, the chat web, oauth2-proxy, a Caddy edge behind a Traefik `Ingress`, one CloudNativePG cluster and the `chat` agent. External Secrets reads every secret from AWS Secrets Manager (ADR 0041). Argo CD tracks `HEAD` at `deploy/chart`; the values are the Application's `helm.valuesObject` ([example](examples/netcup.values.yaml)). The coder is **not** here: adam-rs's chart (`deploy/coder`) deploys it, named in `agents` by card URL.

First install on your own cluster: [Deploy to Kubernetes](../../docs/guides/deploy.md). This is the reference.

![A browser reaches Traefik and the Caddy edge. The edge signs in through oauth2-proxy and Keycloak, serves the web and sends /api and /agui to the orchestrator. The orchestrator uses the CNPG cluster and delegates over A2A to the coder and the chat agent.](readme/shape.svg)

## Objects

- [The core objects](readme/objects-core.md), [more](readme/objects-core-2.md)
- [Database, secrets and the chat agent](readme/objects-data.md), [more](readme/objects-data-2.md)
- [Optional objects and policies](readme/objects-optional.md)

## Parts

- [Commands](readme/commands.md)
- [The PostgreSQL image](readme/postgres-image.md)
- [The BFF-only shape](readme/bff-only.md), [its token and refusals](readme/bff-only-auth.md), [the agents' port](readme/agent-listener.md).
- [The web behind an external edge](readme/external-edge.md), [its effects](readme/external-edge-effects.md).
- [The Platform API under `/v1`](readme/platform-api.md), for the admin area.
- [Signed prompts and the client floor](readme/signed-prompts.md); [follow roles](readme/follow-roles.md).
- [The service account](leaf.md) and [leaf](leaf-token.md); [a person's own coder on dac-plane](dac-plane.md); [the GitHub link](links-github.md) and [the person section](person.md); [the sharing rate limit](sharing-rate-limit.md); [releases](releases.md).
- [Erasing an account](account-erase.md); [blocking a person](kill-switch.md); [reading the answer reports](answer-reports.md); [shared projects](projects.md); [memory](memory.md); [the sign-up gate](signup.md); [a model address per chat](model-relay.md).
- [Sections not on these pages](readme/not-here.md).
