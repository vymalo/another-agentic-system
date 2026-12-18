# Rules the types keep

- **Absent means absent.** Every optional member is `Option<_>` with `skip_serializing_if`; `null` is never written for a missing value.
- **Time is an `i64` of milliseconds**, never `f64`.
- **Outbound is strict, inbound is lenient.** Serialising writes only declared members. `RunAgentInput::parse` drops undeclared members and returns their paths in `ParsedInput::dropped` (the caller logs the warning). A malformed input (missing required member, wrong type, unknown message role) is an `InputError`, rejected before `RUN_STARTED`.
- **Closed enums.** An event `type` this crate does not know does not deserialise. A consumer that must tolerate newer minor versions skips unknown events before handing them to serde.
- Members the schema types as any JSON value are `serde_json::Value`. Where the schema says `not: null` they are `Option<Value>` and a JSON `null` reads as absent.

Example: [constructing events](example.md).
