# A2A extension: thread tools (v1): ask_agent, part 2

Part 2 of [A2A extension: thread tools (v1): ask_agent](ask-agent.md).

**The access tier of an ask** ([`access-tier-v1.md`](../access-tier-v1/5-the-agent-s-duties-2.md#6-the-orchestrators-own-messages-and-sub-agents), ADR 0061): the
tier of the asking agent's thread is not passed down, and `ask_agent` takes no tier argument. What passes is the **cap of the
person's roles on the asked agent**, pinned on its mention when the message was accepted: the orchestrator sends the ask under the
highest tier the asked agent's live card offers within the lower of its `default` and that cap, and the ask fails (no task starts,
`ask_finished` says why) when the card has no tier that low or lists the extension badly. A person with no cap on the asked agent
asks it under none, and an agent whose card lists no tier is asked as it always was.

Next: [part 3](ask-agent-3.md).
