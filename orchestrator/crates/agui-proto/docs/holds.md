# What it holds

- `Event`. One closed `#[serde(tag = "type")]` enum over all 31 event types, with one struct per type named as in the schema (`RunStartedEvent`, ...). Beside it are `EventType` (`ALL`, `as_str`) and `BaseFields` (`timestamp`, `rawEvent`, `metadata`).
- `RunAgentInput`, `Message` (seven roles), `ContentPart`, `PartSource`, `Tool`, `Context`, `ResumeEntry`, `Interrupt`, `RunFinishedOutcome`, `SubagentFinishedOutcome`, `TokenUsage`, `JsonPatchOperation`, a validated `JsonPointer`.
- `AgentCapabilities`: the subset a producer of ours declares; every member optional, and "not declared" is not "unsupported".
- One newtype per id (`ThreadId`, `RunId`, `MessageId`, `ToolCallId`, `SubagentRunId`, `InterruptId`), plain strings on the wire.
- `SCHEMA_1_0` (the vendored schema text) and `PROTOCOL_VERSION = "1.0"`.
- Feature `compact` (off by default): an encoder and incremental decoder for the compact answer stream ([ADR 0118](../../../../docs/architecture/09-architecture-decisions.md)); items are `[1, id, event]`, `[2, seq]`, `[6]`. `tests/compact.rs` round-trips every golden of `docs/api/examples/agui/` and generates `docs/api/examples/agui-cbor/`.
- Feature `testkit`: [the conformance oracle](testkit.md).

