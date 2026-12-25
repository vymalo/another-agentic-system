# Network tier: as built

Part of [the network tier extension (v1)](../network-tier-v1.md).

Proven on mocks only: no agent that keeps a tier has met it. Adam-rs has not built its side, so no card lists the extension today.

**It is off by nature.** There is no switch. An agent that lists the extension gets the chip, the checks and the metadata. For every other agent the message on the wire is the one it always was.

| Place | As built |
|---|---|
| Words and card | `NetworkTier`, `NetworkOffer` and `NetworkListing` in `crates/core/src/network_tier.rs` |
| Decision | `App::resolve_network` and `App::network_for_send` in `crates/app/src/network.rs` |
| Log | `user_message.networkTier`, or `networkTierCap` when a cap applied and the card listed no tier. The echo is `agent_status.data.networkTier` |
| Job | `Job.network` keeps the person's newest choice, for reworks, answers and actions |
| Send | The dispatcher reads the card, then the adapter reads it again (`crates/agent-a2a/src/network_tier.rs`). An in-process agent lists no tier |
| Edit, fork, child session | `networkTier` in the body of the fork and of the start |
| Screen | `GET /api/me`, the capabilities key, a chip and a badge (`web/src/features/network`) |
| Fake agent | the script `networked`, and `FAKE_AGENT_NETWORK_TIERS` of `orch-fake-agent` |

**To use it:** run an agent whose card lists the extension with the tiers its deployment enforces. Then cap a role with `auth.roles.<role>.maxNetworkTier` if it needs a limit.
