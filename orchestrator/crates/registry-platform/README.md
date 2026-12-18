# orch-registry-platform

`AgentRegistry` over the platform's `agent-registry/v1`: the A2A agents another-agentic-platform provisions, listed in one document and read live over plain HTTP.

An adapter of the `AgentRegistry` port in [`orch-ports`](../ports/README.md) ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md), [ADR 0022](../../../docs/architecture/09-architecture-decisions.md)). The contract is the platform's, named by `https://agents.vymalo.com/registry/v1` ([`agent-registry-v1.md`](https://github.com/vymalo/another-agentic-platform/blob/main/docs/extensions/agent-registry-v1.md) there): a JSON linkset shaped like an RFC 9727 API catalog, one `item` per agent service with its service id, a title, optional tags, an optional `audience` and its agent card URL. Nothing else crosses: no release (each card says which it offers, [ADR 0008](../../../docs/architecture/09-architecture-decisions.md)), no prompt, no UI concept. The orchestrator needs no Kubernetes access and no platform SDK ([ADR 0007](../../../docs/architecture/09-architecture-decisions.md)).

Only the [binary](../../bin/orchestrator/README.md) depends on it, behind feature `registry-platform`, and builds one only when `AGENT_REGISTRY_URL` is set. It depends on [`orch-core`](../core/README.md) and [`orch-ports`](../ports/README.md).

- [Fetching and freshness](docs/fetch.md), with its states.
- [Agents and audience](docs/audience.md)
- [API at a glance](docs/api.md) and [the document's rules](docs/document.md)
- Tests: [reader and client](docs/tests.md), [platform client](docs/tests-platform.md)
