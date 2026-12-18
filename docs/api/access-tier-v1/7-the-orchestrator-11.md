# A2A extension: access tier (v1): 7. The orchestrator, part 11

Part 11 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

- It offers the agent's `tiers` up to the person's `maxTier` **for the selected agent** (the member of the capabilities document), each
  with its one-line meaning ([section 3](../access-tier-v1.md#3-the-four-tiers)). A person capped on one agent and not on another sees a chip that
  follows the agent.
- Until the person picks, it shows what the message runs under without a pick, marked as the default, and sends **no** tier. For a
  person with no cap that is the agent's `default`; for one whose cap is lower it is the tier the orchestrator will run the message
  under (the highest within the lower of the default and the cap), so the chip never shows a tier the message does not get.
- Once the person picks, it sends that tier with every message of the thread, and with an edit. A fork continues with the pick of the
  thread it came from. The choice is a per-person convenience kept in the browser. The orchestrator keeps no choice of the thread.

Next: [part 12](7-the-orchestrator-12.md).
