# Network tier: adam's way, a sketch

Part of [the network tier extension (v1)](../network-tier-v1.md).

Adam-rs designs its side in its own ADR. This sketch shows the contract can be built. Today a run pod's NetworkPolicy allows DNS and the internet except private ranges, link-local and the pod and service CIDRs.

```mermaid
sequenceDiagram
  accTitle: Interaction: adam's way, a sketch
  participant C as Coder
  participant R as Run pod
  participant X as Egress proxy
  participant N as The network
  C->>X: PUT /runs/RUN {tier: allow-list} (admin port)
  R->>X: CONNECT crates.io:443 (run credential)
  X->>N: connect (the proxy resolves the name)
  X-->>R: 200, a tunnel
  R->>X: CONNECT example.org:443
  X-->>R: 403, not on the list
```

- The pod's NetworkPolicy allows egress only to the proxy and the agent's own channels (model gateway, thread-tools, relay). It allows no DNS, so the pod cannot tunnel through DNS. The pod gets `HTTPS_PROXY` with a credential of its own run.
- The proxy applies the tier per run. `offline` refuses every `CONNECT`. `allow-list` needs a target on the deployment's list. `open` allows any target whose resolved address is not private, so a rebinding name gets no gap.
- The coder sets a run's tier when a message names one. The run reverts to `default` for a new task.
- Tools that ignore a proxy setting (raw TCP, git over ssh) fail at every tier, which is intended. Not checked: that each tool in the image reads `HTTPS_PROXY`.
