# The orchestrator's configuration file: provisioner

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### `provisioner`

A person's own agents on the platform (the `AgentProvisioner` port). **Absent is off**: nothing changes, and
`--print-config` prints nothing of it.

**On the message path** (ANR-806): with the section, a person's message to the agent the deployment calls `coder`
(its id or one of its aliases, and a kind listed in `kinds`) first asks the platform for **the
person's own agent** of that kind, `<kind>-<owner>`, where `<owner>` is 24 hex digits of the SHA-256 of the person's user id. The agent
is made when there is none (a first message), resumed when it is suspended, and waited for until it is `ready`; only then is
the message written and **sent to that agent** (the registry lists it under `<kind>-<owner>`; the thread's target stays the configured agent). Two messages at once make one agent. The wait ends at `readyTimeoutSecs`: the person gets a
**503** `code: agent_not_ready`, "your coder agent is not ready after 120s", with `Retry-After`, and **nothing is written**
(they send the message again; the agent keeps getting ready meanwhile). A platform that is down is a 503 "your coder agent
could not be made ready"; one that refuses the orchestrator's token or the form is a 500 (the deployment's fault, never the
person's), logged with the cause; an agent the platform reports `Blocked` is waited for (a fresh database or a
referent not made yet passes), except for a reason that waiting cannot clear (`NameConflict`, `CNPGNotInstalled`),
which is a 500 `code: agent_blocked`, "your coder agent is blocked: NameConflict". The shared `chat` agent and any other agent never go through it. A binary built without the Cargo feature `provisioner-platform` refuses
the section (exit 78).

**The account** (ADR 0108): the form the orchestrator sends carries `account`, which the platform charges the agent's pods
to. It is the identity provider's `sub` (trimmed and lower-cased), so **a `provisioner` section needs `auth.mode: jwt`
with `auth.jwt.userClaim: sub`, and startup refuses it otherwise** (exit 78 naming `provisioner`): under `email`, which
is the default, under any other claim, and in a mode that reads the identity header (`proxy_header`, with or without
`devUser`, and `jwt_or_proxy_header`). Moving a deployment to `sub` re-keys its people (their threads and their agents
belong to the id the claim gives), so it is the deployment's own decision. A `sub` that is not
`[A-Za-z0-9._:/-]{1,128}` (an `@` is never one) passes startup and gets a **500** for a message to a provisioned kind:
the platform is not asked, nothing is written, and the cause is logged (`account_not_opaque`), without the person.
The orchestrator sends the account only when it writes the agent: when it creates, resumes or suspends it. **An agent
that is already `ready` is only read, so one made without an account keeps none until something suspends it and a
message resumes it, and nothing in the orchestrator's application suspends an agent today.**

| Key | Meaning |
|---|---|
| `url` | The Platform API's base URL: `http` or `https`, a host, no user name or password. |
| `kinds` | The kinds made for each person: `coder` (the only kind: `workspace` and `factory` were removed 2026-11-30), listed once. The shared chat agent is never provisioned. |
| `forms.<kind>` | The agent form of each kind in `kinds` (the platform's form without `name`, `owner`, `account` and `suspend`, which the orchestrator sets). One per kind, and none for a kind that is not listed. |
| `credentials` | What the orchestrator presents. Two types. `dev-oidc`, the OAuth `client_credentials` grant for the local stack's `mock-oidc`: `tokenUrl`, `clientId`, `clientSecret` (a `{ env }` or `{ file }` reference), and optionally `user`, `audience`, `roles` (the token must carry `platform:agents.own`); a development adapter. `openbao-pki`, **the orchestrator's workload certificate** (ANR-809, [ADR 0110](../../architecture/09-architecture-decisions.md)), presented on the TLS connection with no `Authorization` header: see below. |
| `credentials.address` | `openbao-pki`, required. OpenBao: an `https` URL with a host and no user name, password, query or fragment. The pod's service-account token goes to it. |
| `credentials.caFile` | `openbao-pki`, none. A file of PEM certificates OpenBao's certificate is also checked against, besides the system's roots; read at startup, relative to the file's directory. |
| `credentials.kubernetesMount` | `openbao-pki`, `kubernetes`. The Kubernetes auth method's mount. |
| `credentials.authRole` | `openbao-pki`, required. The role of that method the pod's service account logs in as. |
| `credentials.serviceAccountTokenFile` | `openbao-pki`, the pod's own (`/var/run/secrets/kubernetes.io/serviceaccount/token`). An absolute path, **read at each login**, so a rotated token is used. |
| `credentials.pkiMount`, `credentials.pkiRole` | `openbao-pki`, required. The PKI engine's mount and **this certificate's own role** (client authentication only; not the prompt-signing role). |
| `credentials.spiffeId` | `openbao-pki`, required. `spiffe://<trust domain>/<path>` in its plain form: the one name the certificate must carry. |
| `credentials.ttlSecs` | `openbao-pki`, 60 to 604800 (default 86400). The life asked of each certificate; with no revocation list, a certificate's life is its revocation window. The role's `max_ttl` may cut it. |
| `credentials.renewalMarginSecs` | `openbao-pki`, 1 to 604799 (default 28800), **less than `ttlSecs`**. A certificate is renewed, with a new key, once it has this long left. |
| `credentials.serverCaFile` | `openbao-pki`, none. A file of PEM certificates the platform's listener is checked against, besides the system's roots. |

In the Helm chart the pod has no service-account token of its own. The chart mounts a projected one and sets `credentials.serviceAccountTokenFile` to it. It also mounts `caFile` and `serverCaFile` from `orchestrator.provisioner.caBundles` ([chart README](../../../deploy/chart/README.md)).
| `requestTimeoutSecs` | One request to the platform, 1 to 60 (default 5). |
| `readyTimeoutSecs` | How long to wait for a made or resumed agent to be ready, 1 to 600 (default 120). **The bound of a person's message path**: the application gives up at it (and, as a backstop for an adapter that does not, 10 s later), with the 503 above; it is not the dispatch's timeout. It also bounds how long a routed row waits for its agent in the dispatcher. |

With `credentials.type: openbao-pki`, `url` must be `https` and **no secret is resolved**: the identity is the pod's. The
orchestrator logs in to OpenBao with its service-account token, has the PKI role sign a request with a key made in memory,
**checks the certificate it gets back** (our key, client authentication and not server authentication, exactly the one
`spiffeId`, valid now), presents it on the TLS connection to the platform and renews it before it expires. **If it cannot have a
certificate, it sends nothing** (a message that needs the person's agent then fails as an unavailable or refused platform, never
as an unauthenticated call), and it never falls back to a token. No key, request, certificate or token is in an error, a log line or
`--print-config`. The OpenBao role and the Kubernetes auth role it needs are in
[ADR 0110](../../architecture/09-architecture-decisions.md) and the crate's
[README](../../../orchestrator/crates/platform-credentials-openbao/README.md). **Status: unverified against a live OpenBao or platform**
(tested against a stand-in of OpenBao and a real TLS listener).
