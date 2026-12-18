# A2A extension: access tier (v1): 5. The agent's duties, part 5

Part 5 of [A2A extension: access tier (v1): 5. The agent's duties](5-the-agent-s-duties.md).

**When a cap applies and no tier could be decided. The cap is what travels.** A message of a capped person whose agent's card offered no tier. When the message was written has no tier to pin ([section 7](7-the-orchestrator.md#7-the-orchestrator)), but the cap is still a fact about it. It is logged on the `user_message` (`tierCap`, omitted otherwise), kept on the job (`Job.tier_cap`). Carried by every row the job writes for that message and on its behalf: the delegation, a steer and the delegation it may become. The held text of a Stop & send, a cancel the agent refused, a redelivered message, the delegation of an action. Every rework (a `tierCap` beside `tier` on the `delegate`, `steer` and action outbox rows). When it sends, the dispatcher reads the live card ([section 7](7-the-orchestrator.md#7-the-orchestrator)): a card that still lists no tier gets the plain message. One that lists tiers by then gets the highest one within the lower of its `default` and the cap. So a coder redeployed with `access-tier/v1` while a job of a capped person is queued, retried or reworked is never run at its own `auto`.

Next: [part 6](5-the-agent-s-duties-6.md).
