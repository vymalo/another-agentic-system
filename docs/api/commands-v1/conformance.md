# Commands: conformance and checks

Part of [commands (v1)](../commands-v1.md).

A build is tested for these. The orchestrator's tests are in the named crates, and adam's in its own.

- **The core** (`orch-core`, `src/commands.rs`): well-formed params give an offer sorted by name, with a hint only where the card has one. A name listed twice keeps its first entry. A `null` hint is no hint. Malformed params offer nothing: a bad `commands` list, entry, `name` (missing, empty, spaced or `/`-prefixed), `description` or `argumentHint`.
- **The A2A adapter** (`orch-agent-a2a`, `src/commands.rs`): the offer is read from the exact URI with well-formed params. `commands/v2`, a trailing slash, `Commands/v1` and `command/v1` list nothing. A card that lists it badly is told apart from one that does not list it. The real adam shape is an offer.
- **The capabilities document** (`orch-agui-projection/tests/capabilities.rs`): a card with commands declares them sorted under the URI. A card with none, or an unreadable one, has no key. That keeps the e2e goldens (`docs/api/examples/agui/capabilities-*.json`) unchanged.
- **The agent side** (adam-rs): `card_lists_commands_sorted` and `a_card_without_commands_does_not_list_the_extension` (`crates/adam-a2a/src/extensions.rs`). `crates/adam-a2a-runtime`'s tests cover the invocation, the `//name` literal and the `$` expansion with its bounds. They also cover a form's answer never being a command, and a remote command that cannot be asked.
