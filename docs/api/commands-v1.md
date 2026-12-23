# A2A extension: commands (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/commands/v1`
- **Status:** 🧪 experimental · built on every side, proven only on mocks. `cargo xtask dev e2e commands` (real coder) has not run in CI yet.
- **Decided in:** [ADR 0079](../architecture/09-architecture-decisions.md) and adam-rs ADR 0044 (decision 9).
- **Defined by:** this system. **Served by:** agents with prompt templates of their own (adam-rs `commands/` folder). **Used by:** the orchestrator, to list them; the web, to draw a `/` menu.

## Purpose

An agent knows how it wants to be asked for some things: review a change, explain a file. Those are its prompt templates, and a person should pick one instead of remembering its wording.

The extension is small, and the orchestrator **sends nothing** for it: the command is the person's text, and the agent expands it. The card lists names, descriptions and hints. A message invokes a command **as text**, `/<name>` and the arguments, and the agent expands the template where the message arrives. A `/` word the agent did not offer is plain text. Without the extension nothing changes.

## Parts

- [The card](commands-v1/card.md) and [activation](commands-v1/activation.md).
- [The text form](commands-v1/text-form.md) and [the metadata form](commands-v1/metadata-form.md).
- [4 to 7, conformance](commands-v1/4-the-expansion.md): expansion, orchestrator, web, security.
