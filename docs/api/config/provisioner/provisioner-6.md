# The orchestrator's configuration file: provisioner (6 of 7)

[All parts](../provisioner.md)

| Key | Meaning |
|---|---|
| `credentials.renewalMarginSecs` | `openbao-pki`, 1 to 604799 (default 28800), **less than `ttlSecs`**. A certificate is renewed, with a new key, once it has this long left. |
| `credentials.serverCaFile` | `openbao-pki`, none. A file of PEM certificates the platform's listener is checked against, besides the system's roots. |

In the Helm chart the pod has no service-account token of its own. The chart mounts a projected one and sets `credentials.serviceAccountTokenFile` to it. It also mounts `caFile` and `serverCaFile` from `orchestrator.provisioner.caBundles` ([chart README](../../../../deploy/chart/README.md)).

| `requestTimeoutSecs` | One request to the platform, 1 to 60 (default 5). |
| `readyTimeoutSecs` | How long to wait for a made or resumed agent to be ready, 1 to 600 (default 120). **The bound of a person's message path**: the application gives up at it (and, as a backstop for an adapter that does not, 10 s later), with the 503 above; it is not the dispatch's timeout. It also bounds how long a routed row waits for its agent in the dispatcher. |
