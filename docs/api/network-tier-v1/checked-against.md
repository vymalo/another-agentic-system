# Network tier: checked against

Part of [the network tier extension (v1)](../network-tier-v1.md).

**The A2A specification** ([steps](../steps-v1/checked-against.md)): extensions are objects of the card's `AgentCapabilities` with `uri`, `description`, `required` and `params`. A client activates one with the `A2A-Extensions` header, and its data goes in `metadata`. A `SendStreamingMessage` stream that returns a task begins with it ([steer](../steer-v1.md)).

**Not checked:**

- the hostnames used as examples;
- that each tool the coder runs (cargo, npm, pip, git) honours a proxy setting, and which hosts a registry needs;
- a proxy product's per-user rules;
- which A2A error an agent answers with for a tier it does not honour;
- whether the cluster's network plugin enforces the policy (adam-rs says the same for its own).
