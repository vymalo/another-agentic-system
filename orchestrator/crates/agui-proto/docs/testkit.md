# Conformance testkit

Enable `testkit` as a dev-dependency feature in any crate that emits AG-UI events:

```toml
[dev-dependencies]
orch-agui-proto = { workspace = true, features = ["testkit"] }
```

It pulls in `jsonschema` and `orch-cell` (ADR 0115: the compiled schema and validators are cached in `static` `tokio::sync::OnceCell`s). The wire types themselves depend on nothing of the orchestrator.

- `testkit::assert_conforms(&Event)` and `assert_input_conforms(&RunAgentInput)` serialise the value and validate it against the vendored schema (`#/$defs/Event`, `#/$defs/RunAgentInput`), panicking with the violations and the JSON.
- `assert_json_conforms` and `assert_input_json_conforms` do the same for a `serde_json::Value` (goldens). `event_errors` and `input_errors` return messages instead of panicking.
- `assert_capabilities_conform`, `assert_capabilities_json_conforms` and `capabilities_errors` do the same for `#/$defs/AgentCapabilities`.
- The schema checks structure. Ordering and lifecycle (runs balanced, nothing open at a terminal event) are checked elsewhere.
- The schema is strict on purpose: never use it to validate inbound requests. `RunAgentInput::parse` is the receive path.
- Validation uses `jsonschema` 0.58, with no network: the schema's `$id` is its own base and every `$ref` is local.
