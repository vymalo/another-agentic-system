# Goldens of the AG-UI binding

A golden is a log (`<name>.events.json`) and the frames a viewer is shown for it (`<name>.agui.json`). Both live in [`examples/`](../examples/README.md). Each topic below has the goldens that pin it. `tools/agui-conformance` feeds every one through the reference client.

| Topic | Goldens |
| --- | --- |
| [Live text](words/live-text.md) | `stream` (from `stream.feed.json`) |
| [Reasoning](words/reasoning.md) | `reasoning`, `reasoning-live` |
| [The agent's words](words/answer.md) | `turn-output` |
| [Nested steps](steps/nested-steps.md) | `steps` |
| [Asked agents](steps/asks.md) | `ask-agent`, `steps-ask` |
| [Sessions](steps/sessions.md) | `sessions`, `sessions-child`, `sessions-failed`, `sessions-person`, `sessions-person-child`, `sessions-start-failed` |
| [Usage](steps/usage.md) | `usage` |
| [Typed artifacts](steps/typed-artifacts.md) | `file` |
| [Gate and verifier](gate/verifier.md) | `verify-green`, `verify-red`, `verify-verifier-green`, `verify-verifier-red` |
| [CI results](outbound/frames-ci.md) | `ci` |
| [Sending while working](run/send-while-working.md) | `steer`, `stop-and-send` |
| [Forks](thread/fork.md) | `fork`, `fork-blocked`, `followup` |
| [Titles](thread/titles.md), [descriptions](thread/descriptions.md) | `title`, `description` |
| [Suggestions](thread/suggestions.md) | `suggestions` |
| [MCP servers](thread/mcp-servers.md) | `tools-attach`, `tools-relay` |
