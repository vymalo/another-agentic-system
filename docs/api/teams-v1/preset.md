# A preset

## The shape

`TeamInput` ([`chat.cstack`](../../../orchestrator/schema/chat.cstack)) has:

- `name`: `^[a-z0-9][a-z0-9-]{0,31}$`, unique for the caller.
- `title`: 1 to 120 characters, no controls or edge spaces.
- `lead`: the **name** of a member. Two members may be the same agent, so an agent id would not say who leads.
- `members`, `charter`, `maxHandoffs`, `pushTokens`, `summary`.
- `handoffApproval`: `"ask"` (default), `"auto"` or `{"after": {"seconds": 5..600}}`.
- `checkpoints`: `after` (member names) and `beforePullRequest`.

**Zero is not "the default"**: `maxHandoffs: 0` is `bad_max_handoffs`.

A member is `name`, `target` (`agentId`, optional `release`), `role` (at most 280 characters) and `history` (`agent-keeps`, the default, or `orchestrator-sends`). A preset read back adds `id` (`t-` and 12 of `a-z0-9`), `revision` and `updatedAt`.

## The agents

**Every member's agent MUST be one the caller may use**: their roles grant `agent.invoke` over it and its audience ([ADR 0045](../../architecture/09-architecture-decisions.md)) leaves them in. Otherwise the save is **422 `member_agent_refused`** with `at: members.<i>.agentId`. The answer is the same for an agent the audience shuts out and for one nobody lists, and never names the agent. The check runs on every save.
