# AG-UI binding: Locale (7 of 14)

[All parts](../locale.md)

```
GET /agui/agents/coder/capabilities
custom: {"https://agents.vymalo.com/a2a/extensions/commands/v1": {"commands": [
  {"name": "explain", "description": "Explains a file."},
  {"name": "review", "description": "Reviews a change.", "argumentHint": "<repo>"}]}}
```

## The UI catalog

*Built 2026-10-01 (MVP slice 3, [ADR 0023](../../../architecture/09-architecture-decisions.md));*
**`ui-catalog/v2` since the A2UI v1.0 cutover** ([ADR 0075](../../../architecture/09-architecture-decisions.md), built
2026-11-20). The contract is [`ui-catalog-v2.md`](../../ui-catalog-v2.md): the document declares
`"protocolVersion": "1.0"`, the version continues at 9, and every digest changed with the new member. The retired
`ui-catalog/v1` is no longer detected, and a v1 document — a catalog with no `protocolVersion` — is refused.
Agents are meant to answer and ask through the components the person's screen can show. The web defines
them as an A2UI v1.0 **inline catalog**, `{catalogId, protocolVersion, components: {<Name>: <JSON Schema>}}`,
and sends it with a run; the orchestrator records it in the log and tells the agent (which is the business of
the A2A adapter: the `ui-catalog/v2` extension, detected from the live card, ADR 0008). It relays the catalog
and does not interpret it.
