# Run input keys

Members of `forwardedProps`, read on every run and checked before any write.

| Key | On | Effect and where it shows |
|---|---|---|
| `vymalo.gate` | a run | Asks for the [verification gate](gate/policy.md) |
| `vymalo.uiCatalog` | a run | The UI's component catalog: `ui_catalog` event, `thread.uiCatalog` in the state ([catalog](props/ui-catalog.md)) |
| `vymalo.tools` | the run that creates a thread | Attaches MCP servers: `tools_attached`, `tools_detached`, `thread.tools` ([how](thread/mcp-servers.md)) |
| `vymalo.fork` | the run that creates a thread | A [fork made with its first message](thread/fork-first-message.md) |
| `vymalo.send` | a message sent while a run is open | `"steer"` or `"interrupt"` ([sending](run/send-while-working.md)) |
| `vymalo.mentions` | a message | [Mentions](props/mentions.md) |
| `vymalo.parts` | a message | Data and uploaded file ids; `metadata["vymalo.parts"]` ([`message-parts-v1.md`](../message-parts-v1.md)). `422 parts_unavailable` when `chat.parts` is `false` (on by default) |
| `vymalo.tier` | a message | [Access tier](props/tier.md); `metadata["vymalo.tier"]` |
| `vymalo.networkTier` | a message | [Network tier](props/network-tier.md); `metadata["vymalo.networkTier"]` |
| `vymalo.locale` | a message | [Locale](props/locale.md) hint |
| `vymalo.model`, `vymalo.reasoningEffort` | a message | [Model pick](props/model-pick.md) |

More: A command has no key: it is the message's text, `/name <arguments>` ([commands](props/commands.md)). The `Prompt-User-Signature` header is [not a member](props/signature.md); [checks](props/signature-check.md), [keeping](props/signature-keeping.md).
