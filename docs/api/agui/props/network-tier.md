# Network tier

`forwardedProps["vymalo.networkTier"]` on the run that carries the message (ADR 0062). It is `offline`, `allow-list` or `open`, spelled exactly. `null` or no member means none, and anything else is **400**. It is checked before any write, by the rules of the [access tier](tier.md). Contract: [`network-tier-v1.md`](../../network-tier-v1.md).

- **422** when it is above what the caller's roles allow (`auth.roles.<role>.maxNetworkTier`), or the thread's agent does not list it on its **live** card. **503** when that card cannot be read.
- **Log.** `user_message.networkTier`, or `networkTierCap` when a cap applied and the card listed no tier. The agent's echo is `agent_status.data.networkTier`.
- **Out.** `TEXT_MESSAGE_START.metadata["vymalo.networkTier"]`, on the connect stream and later loads.
- **To the agent.** Only on the person's message to the thread's agent and on what continues it. An asked agent, a verifier and a mentioned agent get none.
