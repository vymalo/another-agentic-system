---
sidebarTitle: "7 · Deployment view"
---

# Deployment view

- **netcup** (`kubectl --context admin@netcup`) is the natural home: CNPG runs
  there and `*.sls.servers.segning.pro` resolves to its Traefik.
- Deployed via ArgoCD from `WhyThatFunction/home-os` like everything else. The Applications are declared there.
  The Helm chart is [`deploy/chart`](../../deploy/chart/README.md) in this repository. Its secrets are `ExternalSecret`s
  on AWS Secrets Manager ([ADR 0041](09-architecture-decisions.md)). The first deployment is one orchestrator process
  (`all`), the web, oauth2-proxy and a Caddy edge behind Traefik. The coder is deployed by adam-rs's chart. Not run on a cluster yet.
- The orchestrator is one image with a role per Deployment ([ADR 0015](09-architecture-decisions.md)).
  `control-plane` pods serve users and `worker` pods do agent work. `all` runs both in one pod, for development and
  small installs.
- The system's own footprint is small: stateless orchestrator replicas, the
  web chat surface (static files behind Caddy), and a Postgres database. Agents run on their hosts.
