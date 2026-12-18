# Steps: checked against

Part of [the steps extension (v1)](../steps-v1.md).

**The A2A specification** (the specification and its extensions topic):

- Extensions are declared in the card's `AgentCapabilities` as objects with `uri`, `description`, `required` and optional `params`.
- A client activates one with the `A2A-Extensions` header, a comma-separated list of URIs. The agent should echo the ones it activated. `Message.extensions` lists the URIs present or contributed.
- Extension data goes in the `metadata` map. A `TaskStatus` has an optional `message` with `parts`.

**This repository's tests:**

- The adapter reads a step from a stream's status message and a polled task's under the same keys (`crates/a2a-mapping`).
- It activates the extension on a send and a resubscribe only for an agent whose live card lists the exact URI. It reads the card for every call (`crates/agent-a2a/tests/steps.rs`).
- The real stack logs steps nested with their paths. It keeps a chatty step to a start, four updates and an end. It ends a step through another replica with the path it started with (`crates/e2e/tests/steps.rs`, `wiremock_agent.rs`).

**Not checked:** how an A2A server holds metadata numbers (none are used), and whether every agent that activates by header also needs `message.extensions`. Both are sent.
