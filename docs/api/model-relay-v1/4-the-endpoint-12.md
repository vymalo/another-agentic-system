# A2A extension: model relay (v1): 4. The endpoint, part 12

Part 12 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

**The web** draws a model chip in the composer, **only when** the selected agent's capabilities document has `custom[<uri>] = {models: [{id, label, contextWindow?}], default}`, the list already cut to the person's
roles. Hidden otherwise: no disabled control, no placeholder. It shows the default until the person picks and then sends the pick with every message of the thread, kept in the browser (a per-person convenience; the
orchestrator stores the pick only on the messages), and forgets a pick that is no longer offered. A thread the person may read and not change has no chip. A message shows the model it was sent under.

Next: [9. Configuration (proposed keys)](4-the-endpoint-13.md).
