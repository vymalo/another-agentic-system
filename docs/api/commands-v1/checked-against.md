# Commands: checked against

Part of [commands (v1)](../commands-v1.md).

- adam-rs `crates/adam-a2a/src/extensions.rs` has `COMMANDS_EXTENSION`, `CommandInfo { name, description, argument_hint }` and `ExtensionConfig::commands`. It sorts by name, writes `argumentHint` only when present, sets `required: false`, and returns `None` for an empty list.
- `crates/adam-a2a-runtime/src/commands.rs` holds the rules of sections 3 and 4:
  - the text form and its `//name` escape, the metadata form, and the form-answer refusal;
  - `$ARGUMENTS`, `$1`–`$9`, `$$`, and one pass;
  - `MAX_COMMAND_ARGUMENTS` 4 KiB and `MAX_COMMAND_EXPANSION` 32 KiB;
  - the `(typed)` marking, and `unavailable` for a remote command that cannot be asked.
- Extension declaration and activation are as in [`access-tier-v1.md`](../access-tier-v1.md).
- The orchestrator's card read and capabilities key are proved on unit and document tests only, with no live agent.

**Not checked:** that a real, pinned adam agent lists these commands and expands them as section 4 says. The A2A error for a refused invocation is adam's choice (`invalid params`, `unavailable` for remote) and the orchestrator does not read it. The web's `/` menu is the next slice.
