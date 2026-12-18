# AG-UI binding: vymalo.* schemas (continued) (1 of 11)

[All parts](../vymalo-schemas-continued-2.md)

## `vymalo.*` schemas (continued)

`a2ui-surface` is the ecosystem's type, not ours: `content` is `{a2ui_operations: [A2UI message]}`
as sent by the agent, all the operations of one surface so far, and the snapshot says `replace: true`
(ADR 0013, [A2UI](../a2ui-generative-ui/a2ui-generative-ui.md#a2ui-generative-ui)).

### `vymalo.limit`

A limit held the run: deferred to the turn of its window, or stopped mid-run ([Limits](../../limits.md#a-run-a-limit-holds)). The message id is `limit-<seq>`, and the activity does not `replace`.
