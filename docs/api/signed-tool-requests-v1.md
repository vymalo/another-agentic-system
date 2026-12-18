# Signed requests to a tool server (v1)

- **Status:** proposed ([ADR 0080](../architecture/09-architecture-decisions.md)). The orchestrator's side is built (`orch-signed-request`, `orch-tools-mcp`, the relay, `toolServers[].signing`) and proven against the real `cratestack-cose` 0.17.2 ([kept true](signed-tool-requests-v1/kept-true.md)). No tool server verifies it yet.
- **Used by** the relay and by tool servers that verify. Not an A2A extension: an agent never sees it.
- **Decided in** [ADR 0080](../architecture/09-architecture-decisions.md), extending [ADR 0024](../architecture/09-architecture-decisions.md). Not here: the agent's token ([`thread-tools-v1.md`](thread-tools-v1/token.md)).

![One signed call, relay to tool server](signed-tool-requests-v1/flow.svg)

[Purpose](signed-tool-requests-v1/purpose.md), [header](signed-tool-requests-v1/header.md), [claim object](signed-tool-requests-v1/claim-object.md), [payload](signed-tool-requests-v1/payload.md), [body digest](signed-tool-requests-v1/body-digest.md), [time](signed-tool-requests-v1/time.md), [replay](signed-tool-requests-v1/replay.md), [checks](signed-tool-requests-v1/checks.md), [keys](signed-tool-requests-v1/keys.md), [worked example](signed-tool-requests-v1/example.md), [its bytes](signed-tool-requests-v1/example-bytes.md), [its header](signed-tool-requests-v1/example-header.md), [security](signed-tool-requests-v1/security.md), [kept true](signed-tool-requests-v1/kept-true.md), [verified](signed-tool-requests-v1/verified.md).
