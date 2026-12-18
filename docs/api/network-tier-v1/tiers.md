# Network tier (v1): the three tiers

Part of [A2A extension: network tier (v1)](../network-tier-v1.md).

## 3. The three tiers

A closed list ([ADR 0004](../../architecture/09-architecture-decisions.md)), ordered `offline` < `allow-list` < `open`.

| Tier | What the agent's code may reach |
|---|---|
| `offline` | Only the agent's own channels. No registry, forge or web: a step that needs one fails. Local work is unaffected |
| `allow-list` | `offline` plus **the deployment's list** of hosts (package registries, the forge). Example, not a contract: `crates.io`, `registry.npmjs.org`, `pypi.org`, `github.com` |
| `open` | The public internet as the deployment allows. **Private and link-local ranges and the cloud metadata address stay refused at every tier** |

What is outside a tier the agent does not reach by another route: no mirror, tunnel or fetching tool. The step fails and the agent names the tier it needed.

The tier is independent of the access tier: `edits` with `offline`, or `plan` with `open`. It never grants what the deployment's network policy withheld ([security](6-sub-agents-nothing-is-passed-down.md#9-security)).
