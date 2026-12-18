# another-agentic-system chart

The orchestration layer for a real deployment, on the `netcup-k8s` cluster: the orchestrator, the chat web,
oauth2-proxy, a Caddy edge behind a Traefik `Ingress`, one CloudNativePG cluster and the `chat` agent, with every secret
read from AWS Secrets Manager by External Secrets. The decision is
[ADR 0041](../../docs/architecture/09-architecture-decisions.md). Argo CD (home-os)
tracks this repository's `HEAD` at `deploy/chart`; the deployment's own values are the Application's `helm.valuesObject`
([`examples/netcup.values.yaml`](examples/netcup.values.yaml)). The coder is **not** here: it is deployed by adam-rs's chart
(`deploy/coder`, release `coder`, the same namespace) and named in `agents` by its card URL.

**Installing it for the first time** on a cluster of your own: [Deploy to a Kubernetes cluster](../../docs/guides/deploy.md)
is the task, from an empty namespace to a person signed in. This page is the reference.

```mermaid
flowchart LR
  B[Browser] -->|https| T[Traefik<br/>TLS: cert-manager]
  T --> E[edge: Caddy]
  E -->|forward_auth| P[oauth2-proxy<br/>keycloak-oidc]
  P -. OIDC .-> K[(Keycloak<br/>auth.verif.fyi, realm vymalo)]
  P -. "sessions, optional<br/>oauth2Proxy.sessionStore: redis" .-> R[(Redis<br/>our pod)]
  E -->|/api, /agui<br/>Bearer ID token| O[orchestrator<br/>role all, 1 replica]
  E -->|everything else| W[web]
  O -. JWKS .-> K
  O --> PG[(CNPG<br/>another-agentic-db)]
  O -->|A2A + bearer| C[coder<br/>adam-rs chart]
  O -->|A2A + bearer| CH[chat<br/>adam-agent]
  C -->|thread tools, http| O
  O -. "MCP + bearer<br/>webSearch, optional" .-> S[websearch<br/>our pod]
  C -. MCP + bearer .-> S
  S -.-> BR[(Brave API)]
  O -. "MCP + bearer<br/>optional" .-> C7[(Context7<br/>hosted)]
  CH -->|"database agent<br/>role agent"| PG
  C -. "a database and a role per coder<br/>sharedDatabase.coders, optional" .-> PG
  CH -->|thread tools, http| O
  ES[ExternalSecrets<br/>ssegning-aws<br/>prod/another-agentic/env] -.-> O & P & CH & R
```

| Object | What |
|---|---|
| `Deployment` orchestrator | one process, `server.role: all`; **one replica, `Recreate`** (the artifact store is a directory on a ReadWriteOnce volume, [ADR 0032](../../docs/architecture/09-architecture-decisions.md)); uid 65532, read-only root; probes `/healthz`, `/readyz` (503 until the issuer's keys are fetched); restarts on a new ConfigMap |
| `ConfigMap` orchestrator | `config.yaml` and `agents.yaml`; no secret in it, only `{ file }`/`{ env }` references; `server.environment: production` is not a value. `auth.mode` and `auth.defaultRole` are values, `jwt` and `null` by default ([the edge's identity stamp](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-edges-identity-stamp-adr-0119)) |
| `PersistentVolumeClaim` | `<fullname>-artifacts`, kept when the release goes (`helm.sh/resource-policy: keep`, Argo `Delete=false,Prune=false`); not rendered with [`orchestrator.artifacts.store: s3`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#artifacts-in-s3-and-rustfs) |
| `Deployment` web | the web's static export served by Caddy ([`web/Caddyfile`](../../web/Caddyfile): the shells of `/threads/*` and `/s/*`, the headers and the content security policy's header half), built with `NEXT_PUBLIC_SIGN_IN_PATH=/oauth2/start` ([`web.yml`](../../.github/workflows/web.yml)); not rendered with `web.enabled: false` ([the BFF-only shape](#the-bff-only-shape-the-web-and-the-edge-off)) |
| `Deployment` oauth2-proxy | `v7.15.5`, provider `keycloak-oidc`, auth_request mode, secrets from the environment; not rendered with `edge.enabled: false` |
| `Deployment` edge + `ConfigMap` | Caddy 2.11.4, [`files/Caddyfile`](files/Caddyfile), `NET_BIND_SERVICE` added to the dropped capabilities; not rendered with `edge.enabled: false` |
| `Ingress` | Traefik, host `host`, TLS from the `cert-manager` issuer `ingress.clusterIssuer`; not rendered with `edge.enabled: false` |
| `Middleware` (Traefik) | **off by default** (`ingress.rateLimit.enabled`): [a limit per client address](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#a-limit-per-client-at-the-edge) on that Ingress, a `RateLimit` the Ingress names in `traefik.ingress.kubernetes.io/router.middlewares` |
| `PrometheusRule` (Prometheus Operator) | **off by default** (`alerts.enabled`): [example alert rules](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#alert-rules) for running out of dispatcher slots, outbox age, pool connections, the orchestrator's own time per event (`alerts.hopEvent`, ADR 0127) and, by a second switch, the run-pod quota |
| `Cluster` (CNPG) | **one**, `another-agentic-db`: the orchestrator's database (its connection string is the `uri` key of `another-agentic-db-app`) and, beside it, [a role and a database per agent](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#one-database-cluster) |
| `ObjectStore` + `ScheduledBackup` (CNPG), `ExternalSecret`, a plugin on the `Cluster` | **off by default** (`backup.enabled`): [continuous backups of that cluster to S3](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#backups) by the barman-cloud plugin; a restore is a new cluster: [`examples/restore-cluster.yaml`](examples/restore-cluster.yaml) to try it, [`examples/restore-cutover.yaml`](examples/restore-cutover.yaml) to replace a lost one |
| `Database` (CNPG) ×1 | `agent`, owned by the role `agent` (the chat agent's runs); one more per coder in `sharedDatabase.coders` (or `coder`, with the older `sharedDatabase.coder.enabled`) |
| `ExternalSecret` ×4 | `ssegning-aws` / `prod/another-agentic/env`: [the properties](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-aws-secret); the fourth makes the chat agent's database Secret, and one more each coder's (`sharedDatabase.coders`) |
| `Deployment` chat + `ConfigMap` | `adam-agent` (the adam image, entrypoint replaced) over [`files/chat/`](files/chat/) (`instructions.md`, the `subagents/` and the `modes/` a person picks from, `agent-mode/v1`), copies of `dev/agents/chat/agent/` that CI keeps equal; see [the chat agent's helpers](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-chat-agents-helpers) |
| `Deployment` + `Service` + `ConfigMap` oauth2-redis, `ExternalSecret`, `NetworkPolicy` | **off by default** (`oauth2Proxy.sessionStore: redis`): [a small Redis for oauth2-proxy's sessions](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#sessions-in-redis); uid 999, read-only root, no persistence unless asked; reached by oauth2-proxy only |
| `Deployment` + `Service` websearch, `ExternalSecret`, `NetworkPolicy` | **off by default** (`webSearch.enabled`): [our search pod](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#web-search-and-context7), `dev/searxng-mcp` on Brave; uid 1000, read-only root; probes `/healthz`; a fourth ExternalSecret and a sixth NetworkPolicy when on |
| `NetworkPolicy` ×5 | ingress to each pod only from the pods that need it; egress open (the search pod's is closed: DNS and the public internet). Four with `web.enabled: false` (the web's goes), three with `edge.enabled: false` (the edge's and oauth2-proxy's go), and the orchestrator's admits `networkPolicy.bff` and `networkPolicy.callers` ([the BFF-only shape](#the-bff-only-shape-the-web-and-the-edge-off)) |
| `Ingress` + `Deployment` + `Service` + `ConfigMap` files, `NetworkPolicy` | **off by default** (`rustfs.ingress.enabled`, needs `rustfs.enabled`): [the public files host of RustFS](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-files-host-adr-0058), a Traefik `Ingress` with TLS in front of a small Caddy proxy (the edge's image) in front of the RustFS Service; uid 65532, read-only root, TCP probes; the proxy routes the artifact keys of the bucket and nothing else; in from the ingress controller's namespace, out to DNS and RustFS |

```sh
# Needs Helm 4.3.2 (CI's version, and the only major supported since ADR 0105), nothing else. The chart needs Kubernetes 1.37 or later
# (`kubeVersion`, ADR 0105) and refuses to render without a host and an issuer.
helm lint deploy/chart -f deploy/chart/examples/netcup.values.yaml
helm template another-agentic-system deploy/chart --namespace another-agentic-system -f deploy/chart/examples/netcup.values.yaml
sh deploy/chart/tests/render-check.sh                     # the guarantees, asserted on the render and on the refusals
cargo test --manifest-path tools/xtask/Cargo.toml chart::bump_tag   # the tag bump
cargo test --manifest-path tools/xtask/Cargo.toml -- --ignored chart::release_pin   # a release pins a copy by version and digest (needs git and helm)
cargo xtask chart print-config deploy/chart/examples/netcup.values.yaml bin ./orchestrator            # a local binary reads the rendered configuration
cargo xtask chart print-config deploy/chart/examples/netcup.values.yaml docker ghcr.io/vymalo/another-agentic-system/orchestrator:sha-d44f285   # CI's form
```

## The PostgreSQL image

`database.imageName` defaults to a pinned CloudNativePG standard image (tag and digest; `render-check.sh` asserts it). To move it, change the tag and digest together. CNPG 1.30 runs PostgreSQL 15 to 18, so the default is 18; a PostgreSQL 19 standard image waits for CNPG 1.31. A major move is CNPG's offline in-place upgrade; take a new base backup after it. **PostgreSQL 18 is the floor** ([ADR 0107](../../docs/architecture/09-architecture-decisions.md)): the orchestrator refuses an older server at its first migration and exits 78, and the render refuses first a `database.imageName` whose tag is below 18 or names no major (no tag, a digest alone, `latest`); empty is CloudNativePG's own default image, which the chart does not check. The orchestrator's own tests run on PostgreSQL 18.7 and 19.0, and the local stack on 19.0.

## The BFF-only shape (the web and the edge off)

A deployment can put its own BFF (the API its pages call) in front of the orchestrator and turn this chart's two public surfaces
off: `web.enabled: false` and `edge.enabled: false`. Then

- the web's Deployment, Service and mobile-app-links ConfigMap, the edge's Deployment, ConfigMap and Service, oauth2-proxy and
  its ExternalSecret, the edge's Ingress and the `web`/`oauth2-proxy` NetworkPolicies render nothing;
- the orchestrator's NetworkPolicy admits `networkPolicy.bff` — a namespace and the labels of the BFF's pods. It also
  admits each entry of `networkPolicy.callers`, the same shape under any name. The render needs one of the two. It admits the chat
  agent and `networkPolicy.agentCallers` only if their own values say so, and on the agents' port when
  `orchestrator.agentListener` is on (ADR 0122). `orchestrator.agentListener.tls.secretName` names a `kubernetes.io/tls` Secret that the
  agents' port presents (`server.agentListener.tls`, mounted at `/run/secrets/agent-tls`), and the agents are then given an `https` URL. `orchestrator.agentListener.verify` (off by default; ADR 0126) renders `server.agentListener.verify`: each call to the thread tools then needs a `Request-Signature` of a leaf of kind `agent`, checked against the identity provider's Redis. Its URL is a key of the Secret `verify.redisUrlSecret` (mounted, read as `{ file }`), `idpKeys` are required, an optional CA ConfigMap is mounted. Turn it on only when the agents sign;
- `auth` is the BFF's own token: `userClaim: sub`, `audiences: [orchestrator]` (the audience the deployment's identity provider issues for this API),
  and `rolesClaim` as before (`agentic_roles`). The person is the token's subject; the token rules are those of
  [ADR 0033](../../docs/architecture/09-architecture-decisions.md), amended 2026-11-24 for this case;
- the render refuses these settings by name ([`templates/_validate.tpl`](templates/_validate.tpl)). With the edge off:
  `ingress.enabled`, an `oauth2Proxy.sessionStore` other than `cookie`, and `networkPolicy.enabled` with no `networkPolicy.bff`.
  Also with the edge off, `auth.browser.enabled` unless you set `web.apiOrigin`
  ([the web behind an external edge](#the-web-behind-an-external-edge)). With the web off: `mobileAppLinks.enabled`. An orchestrator that no pod may call is
  broken, not quiet.

[`tests/bff-only.values.yaml`](tests/bff-only.values.yaml) is the shape `render-check.sh` asserts (the absences, the single peer,
the rendered `auth.jwt`) and that `deploy.yml` has the pinned orchestrator image read with `--print-config`. The `orchestrator`
audience itself is the deployment's identity provider's to issue (card F9); this chart only names the value.

## The web behind an external edge

A deployment can serve this chart's web on its own host and put the API behind an edge of its own. That edge checks the
person's token and stamps the request. Set:

- `edge.enabled: false`, `ingress.enabled: false` and `web.enabled: true`;
- `web.apiOrigin`: the origin of that edge, such as `https://api.example.com`;
- `auth.mode: jwt_or_edge` or `edge`: the orchestrator reads that edge's stamp;
- `auth.browser.enabled: true`: the page signs in itself and sends DPoP-bound tokens, because it has no cookie on the API's origin
  ([ADR 0054](../../docs/architecture/09-architecture-decisions.md));
- `networkPolicy.webCallers`: the namespace and pod labels of the gateway that serves the web's host.

Then the chart:

- serves the web's `/config.json` from the ConfigMap `<release>-web-config`: `apiOrigin`, `issuer` (`auth.issuer`), `clientId` and
  `scope` (`auth.browser`), and `signIn: redirect`. The page then signs in without asking the API first;
- adds the API's origin to the web's content security policy (`WEB_CSP_CONNECT_SRC`, beside the issuer's origin);
- writes no `auth.dpop` and no `auth.browser` into the orchestrator's file. The external edge verifies the proofs, and the
  orchestrator refuses a DPoP request. So `orchestrator.replicas` may be more than one;
- renders the web's NetworkPolicy with `networkPolicy.webCallers` as its only peers.

The edge must route `/rpc`, `/public/rpc` and `/api` to the orchestrator and answer CORS for the web's host. It need not let any
request through without a credential. The page reads its issuer from `/config.json`. That needs a web image that reads
`issuer` and `scope` there (0.31.0 or later). The identity provider needs a public client (`auth.browser.clientId`) whose redirect URI is
`https://<host>/auth/callback`, and must answer CORS for the web's host.

`templates/_validate.tpl` refuses a `web.apiOrigin` that is not an https origin in normal form. It also refuses one with this
chart's edge on, without `auth.browser.enabled`, with a token mode (`auth.mode: jwt`), or with the web off. With the policies on, `web.apiOrigin` needs
`networkPolicy.webCallers`, and `networkPolicy.webCallers` needs `web.apiOrigin`. With the edge off and no
`web.apiOrigin`, the web's policy admits no pod (`ingress: []`). [`tests/web-external-edge.values.yaml`](tests/web-external-edge.values.yaml)
is the shape `render-check.sh` asserts.

## The orchestrator's own service account and leaf

The pods have a ServiceAccount of their own, and `orchestrator.leaf` gives them a signing leaf: see [the page](leaf.md).

## Signed prompts and the client floor

Three values, each written to the orchestrator's file only when set; the default render has none of the keys.

| Value | Renders | Rule |
|---|---|---|
| `auth.signingClients` | `auth.signingClients` | A list of client ids (the token's `azp`, or `x-edge-kind` behind the edge: `phone`, `desktop`, `web`). A listed client's new prompt must carry the `Prompt-User-Signature` envelope, or it is a 403 ([ADR 0087](../../docs/architecture/09-architecture-decisions.md)). At most 64, each 1 to 256 printable characters, none twice. A list needs `server.publicOrigin` |
| `server.publicOrigin` | `server.publicOrigin` | The canonical API origin, the audience of a signed prompt: `https://host`, lower case, no path or trailing slash, https only |
| `server.minClientVersion` | `server.minClientVersion` | One to four dotted numbers, as a string (`"4.0.0"`). An older client, or one that sends no `X-Client-Version`, gets a 426 ([client-version.md](../../docs/api/client-version.md)) |

`templates/_validate.tpl` refuses a list with no origin, a malformed origin or version, a duplicate and an overlong list. The
orchestrator refuses the same when it reads its file. [`tests/signing.values.yaml`](tests/signing.values.yaml) is the production shape.
`render-check.sh` asserts the render with and without it, and each refusal.

## Follow roles

| Value | Renders | Rule |
|---|---|---|
| `auth.followRoles.maxAgeHours` | `auth.followRoles.maxAgeHours` | A whole number of hours, 1 to 720, or `null` (the default: no key is written and the orchestrator's own 168 hours, seven days, apply). It is how old the roles last seen for a person may be when an API key that follows its maker is used ([API keys](../../docs/api/api-keys/roles.md)). The render refuses it with `auth.mode: edge`, which has no roles claim |

## A person's own coder on dac-plane (`orchestrator.dacPlaneProvisioner`)

Off by default. The image must be built with `ORCH_FEATURES=provisioner-dac-plane`. The keys, the bearer and CA mounts and the
render checks are on [their own page](dac-plane.md).

## The GitHub link (`orchestrator.links.github`)

Off by default. The values, the secrets and the render checks are on [their own page](links-github.md).

## Releases

What a release `vX.Y.Z` publishes, its tags, what is signed and how to verify it: [Releases](releases.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- The AWS secret
- Values
- One database cluster
- Scaling the database (issue #290)
- An external database
- Backups
- Sharing a thread
- A limit per client at the edge
- Alert rules
- Tokens in the browser (ADR 0054)
- The edge's identity stamp (ADR 0119)
- Web search and Context7
- Sessions in Redis
- What the owner does
- The chat agent's helpers
- Several orchestrator replicas
- Artifacts in S3 and RustFS
- The files host (ADR 0058)
- Moving the files of the directory store to the bucket (ADR 0058, A5.4)
- The key of the stored secrets (ADR 0046, slice 3)
- The usage ledger: run the backfill once (ADR 0065)
- The run routes (ADR 0084, cards ANR-378 and ANR-578)
- The model-credential injector (S9)
- The browser agent (ADR 0057)
- The coder
- Several coders, one per GitHub owner
- Not in v0
- Unverified
