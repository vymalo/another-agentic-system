# Tests

`cargo test -p orch-agui-proto`:

- **`tests/wire.rs`:** literal wire JSON for every event type (all optional members set, and required only) and every message role, parsed and serialised back to the identical JSON; the `EventType` list equals the schema's enum, in order; unknown types and missing members are errors.
- **`tests/conformance.rs`:** every fixture and constructor validates against the schema; the absent-not-null check (a required-only value writes exactly the schema's `required` members); negative cases prove the oracle can say no.
- **`tests/input.rs`:** unknown members stripped with reported paths, open objects kept whole, malformed inputs rejected.
- **`tests/props.rs`:** proptest generators for every event type and `RunAgentInput` check round trips through text and `Value`, schema conformance, and that unknown members never change the typed view.
- **`tests/capabilities.rs`:** the `AgentCapabilities` wire shape with every member set, round trip, an empty document, and the oracle refusing an undeclared member or `subagents` as a flag.
- **`tests/schema.rs`:** the sha256 in [the schema page](schema.md) matches the vendored file.
