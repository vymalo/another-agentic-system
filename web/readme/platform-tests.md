# Platform tests

Part of [web — chat surface](../README.md).

`pnpm test:e2e:platform` runs the admin area in Chromium against the **real Platform API** and its operator, in a kind cluster. The other tests of `/admin` use the mock of `mock/platform.ts`. The orchestrator is still the mock's: the admin area asks it only who is signed in.

```sh
cargo xtask cluster platform-up     # from the repository root; needs docker, kind, kubectl, helm and curl
(cd web && pnpm test:e2e:platform)
cargo xtask cluster platform-down
```

The cluster is a throwaway. Its parts are in `dev/platform/`, and `UPSTREAM` there pins the version of the platform. To test a Platform API that is not released, set `PLATFORM_CHARTS` to a folder of its two charts, `aap-operator-crds` and `aap-operator`. Load its images into the node too.

| Port | What |
|---|---|
| 3000 | the app, which forwards `/rpc` and `/v1` to the edge |
| 4110 | the edge (`e2e-platform/edge.ts`): it adds a bearer token to `/v1` and sends the rest to the mock orchestrator |
| 4010 | the mock orchestrator |
| 18104 | the mock issuer in the cluster (`dev/mock-oidc`), which signs the tokens |
| 18105 | the Platform API |

```mermaid
sequenceDiagram
    participant P as Playwright (admin.spec.ts)
    participant W as The page (/admin)
    participant E as The edge (edge.ts)
    participant A as Platform API
    participant O as Operator
    P->>W: fill the form, Save
    W->>E: PUT /v1/… with If-Match
    E->>A: the same, with a bearer token
    alt the form is wrong
        A-->>W: 422 with the box it is about
    else saved
        A->>O: the resource changes in Kubernetes
        O-->>A: the status
        W->>E: GET /v1/…
        E->>A: the same
        A-->>W: the state the page shows
    end
```

The states the tests take an agent through:

```mermaid
stateDiagram-v2
    [*] --> Saving: create
    Saving --> Ready: the pod answers
    Ready --> Blocked: an edit the operator refuses
    Ready --> Suspended: Suspend
    Blocked --> Suspended: Suspend
    Suspended --> Suspended: Resume refused, the configuration is still wrong
    Suspended --> Ready: Resume
    Ready --> [*]: Delete
```

What these tests do not show: a sign-in with DPoP, a real identity provider, and an agent that answers. The agents run a stand-in image that only answers the probes.
