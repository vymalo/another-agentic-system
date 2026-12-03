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
| `PrometheusRule` (Prometheus Operator) | **off by default** (`alerts.enabled`): [example alert rules](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#alert-rules) for running out of dispatcher slots, outbox age, pool connections and, by a second switch, the run-pod quota |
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
sh deploy/chart/tests/bump-tag-test.sh                    # the tag bump
sh deploy/chart/tests/release-pin-test.sh                 # a release pins a copy by version and digest (needs git and helm)
sh deploy/chart/tests/print-config.sh deploy/chart/examples/netcup.values.yaml bin ./orchestrator            # a local binary reads the rendered configuration
sh deploy/chart/tests/print-config.sh deploy/chart/examples/netcup.values.yaml docker ghcr.io/vymalo/another-agentic-system/orchestrator:sha-d44f285   # CI's form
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
  `orchestrator.agentListener` is on (ADR 0122);
- `auth` is the BFF's own token: `userClaim: sub`, `audiences: [orchestrator]` (the audience the deployment's identity provider issues for this API),
  and `rolesClaim` as before (`agentic_roles`). The person is the token's subject; the token rules are those of
  [ADR 0033](../../docs/architecture/09-architecture-decisions.md), amended 2026-11-24 for this case;
- `ingress.enabled` and `auth.browser.enabled` must be off with the edge, `mobileAppLinks.enabled` with the web, and
  `oauth2Proxy.sessionStore` must be `cookie`. Each is refused by name ([`templates/_validate.tpl`](templates/_validate.tpl)), and
  so is `networkPolicy.enabled` with the edge off and no `networkPolicy.bff`: an orchestrator no pod may call is broken, not
  quiet.

[`tests/bff-only.values.yaml`](tests/bff-only.values.yaml) is the shape `render-check.sh` asserts (the absences, the single peer,
the rendered `auth.jwt`) and that `deploy.yml` has the pinned orchestrator image read with `--print-config`. The `orchestrator`
audience itself is the deployment's identity provider's to issue (card F9); this chart only names the value.

## A person's own coder on dac-plane (`orchestrator.dacPlaneProvisioner`)

Off by default: with an empty `orchestrator.dacPlaneProvisioner.surfaceUrl` nothing is rendered and the configuration has no `dacPlaneProvisioner` key.
The keys are those of [`docs/api/config/dac-plane-provisioner.md`](../../docs/api/config/dac-plane-provisioner.md); `values.yaml` lists them.

- **The image must be built with the Cargo feature `provisioner-dac-plane`** (the Dockerfile build arg `ORCH_FEATURES=provisioner-dac-plane`; the feature is off
  by default). The render cannot see the image: a binary without the feature exits 78 on the key.
- The section needs `auth.mode: jwt`, `auth.userClaim: sub` and an agent `coder` (id or alias) in `agents`; the render refuses anything else.
  `surfaceUrl` and `a2aUrl` (https), `tenantId`, `runtimeProviderId`, `environmentProviderId` (UUIDs) and `role` are required.
- The bearer is a file, never a value. Name **one** source: `bearerToken.existingSecret` (+ `key`, default `token`), a Secret of the release's namespace
  that a token refresher keeps current, mounted read-only as a directory at `/run/secrets/dac-plane-bearer/token`; or `bearerToken.property`, a property of
  the AWS secret (`externalSecrets.enabled`), which the orchestrator's ExternalSecret copies as `dac-plane-bearer-token` and the pod reads at
  `/run/secrets/orchestrator/dac-plane-bearer-token`. The optional CA is `ca.existingSecret` (+ `key`, default `ca.crt`), mounted read-only at
  `/run/secrets/dac-plane-ca/ca.crt`. The chart writes `bearerTokenFile` and `caFile` itself.
- `owners` (24 lowercase hex digits each) is **required when `orchestrator.provisioner` is on too**; alone, empty means every owner.
- The chart restricts no egress of the orchestrator, so it writes no NetworkPolicy rule for the two origins.

[`tests/dac-plane.values.yaml`](tests/dac-plane.values.yaml) and [`tests/dac-plane-property.values.yaml`](tests/dac-plane-property.values.yaml) are the shapes
`render-check.sh` asserts.

## Releases

Production runs **fixed versions**: a release `vX.Y.Z` publishes the two images and this chart at `X.Y.Z`, and a deployment pins
those, not a `sha-<7>` from `main` ([ADR 0106](../../docs/architecture/09-architecture-decisions.md)).

| What | Where | Tags |
|---|---|---|
| The orchestrator | `ghcr.io/vymalo/another-agentic-system/orchestrator` | `X.Y.Z`, `X.Y` (the highest patch of its minor); never `latest` |
| The web | `ghcr.io/vymalo/another-agentic-system/web` | the same |
| This chart | `oci://ghcr.io/vymalo/another-agentic-system/charts/another-agentic-system` | `X.Y.Z`, with both images pinned to `X.Y.Z` **and their digests** |

```mermaid
sequenceDiagram
  participant M as main
  participant CI as orchestrator.yml, web.yml
  participant RP as release-please.yml
  participant R as release.yml
  participant G as ghcr.io
  M->>CI: a commit that changes their paths
  CI->>G: sha-<7>, after the checks pass
  CI->>M: bump-tag.sh writes values.yaml (sha-<7>)
  RP->>M: the release PR merges: vX.Y.Z (changelog, Chart.yaml, the Tauri app)
  M->>R: the tag
  R->>R: the newest commit at the tag that changed each workflow's paths
  R->>G: wait for its sha-<7>, check the revision label (and the web's inlined commit)
  R->>G: copy by digest to X.Y.Z and X.Y, sign, SBOM and provenance
  R->>G: the chart X.Y.Z, its copy pinned by version and digest, signed
```

```mermaid
stateDiagram-v2
  [*] --> Tagged: release PR merged
  Tagged --> Waiting: images job
  Waiting --> Refused: the run of that commit failed, or a label is wrong
  Waiting --> Copied: sha-7 present, revision checked
  Refused --> Waiting: re-run its failed jobs, then workflow_dispatch with the tag
  Copied --> Published: chart pushed (never over a published version), all signed
  Published --> [*]
```

- **Nothing is rebuilt.** A release commit changes only the changelog and the version files, which are in neither image
  workflow's paths, so `release.yml` takes, for each image, the newest commit at or before the tag that changed that workflow's
  `on.push.paths` ([`tools/release-source.sh`](../../tools/release-source.sh) reads them from the workflow itself): the same tree, under
  those paths, as the tag. It waits for that commit's `sha-<7>` (pushed only after its checks passed), refuses an image whose
  `org.opencontainers.image.revision` label is another commit, and for the web also one whose export does not inline that commit
  and `/oauth2/start` (`NEXT_PUBLIC_SIGN_IN_PATH`, the one build-time value this chart needs). Then it copies the image **by digest**.
- **Signed and attested.** Each image digest and the chart get a cosign keyless signature from this workflow; each image an SPDX
  SBOM and a provenance attestation (of the publishing run; the summary names the run that built it). Check one before you pin it:

  ```sh
  cosign verify ghcr.io/vymalo/another-agentic-system/orchestrator:X.Y.Z \
    --certificate-oidc-issuer https://token.actions.githubusercontent.com \
    --certificate-identity-regexp '^https://github\.com/vymalo/another-agentic-system/\.github/workflows/release\.yml@refs/(tags/v|heads/main$)'
  gh attestation verify oci://ghcr.io/vymalo/another-agentic-system/orchestrator:X.Y.Z -R vymalo/another-agentic-system
  ```

- **Git keeps `sha-<7>`.** The packaged chart is a copy whose `orchestrator.image` and `web.image` are set to `X.Y.Z` and their
  digests by [`release-pin.sh`](release-pin.sh), which refuses the file git tracks: on `main`, `bump-tag.sh` stays the only writer of
  those tags, so a render from git and the published chart are told apart by their tags. `_validate.tpl` accepts a first-party tag
  `X.Y.Z` only with its digest, and never `X.Y` or `latest`.
- **Versions are release-please's.** `Chart.yaml`'s `version` and `appVersion` carry `# x-release-please-version` and are in the
  config's `extra-files`, beside the Tauri app's three files; [`tools/check-release-version.sh`](../../tools/check-release-version.sh)
  holds them, and a tag whose files disagree publishes nothing. The chart said 0.2.0 when the manifest said 0.8.0: the first release
  after the markers makes them one version. A new version changes the labels `helm.sh/chart` and `app.kubernetes.io/version`, and
  the checksums of the configuration and the Secrets include them, so **a release rolls those pods once** even when nothing else moved.
- **A re-run never overwrites.** An image tag `X.Y.Z` that exists must already be the same digest; a published chart version must
  have the same `values.yaml`, and is then only signed again. A failed publish is re-run with `workflow_dispatch` and the tag, from `main`.
- **A dry run on pull requests** that touch the chart, the release config or the scripts: the markers, the commit each workflow
  would give, the pin, the lint and the package, with placeholder digests; nothing is pushed or signed.
- **The first time**, GHCR makes the chart's package (`charts/another-agentic-system`) private: make it public in the package's
  settings, then check an anonymous pull.

A deployment that pins a release sets the chart's version and leaves the image values alone (they are the package's). *Unverified
until a tag runs it*: the whole of `release.yml` outside its dry run (waiting, the copy by digest, cosign, the attestations, the OCI
push and its "not found" answer with Helm 4), and that release-please moves the two marked lines of `Chart.yaml` as it moves the
Tauri app's `Cargo.toml`.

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
