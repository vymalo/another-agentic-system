# History: request

Part of [Thread history pages](../history.md). `Accept: application/json`. No cursor header: the position is the query.

| Query | Meaning |
|---|---|
| `before` | An integer `seq`, normally the `start` of the page the caller holds: the turns that precede the chain holding that event. Absent: the newest turns. Beyond the log counts as absent; `0` or less is a 400. |
| `limit` | Turns, `1` to `server.history.maxTurns` (100); default `ui.history.pageTurns` (20). The web grows it per older page (20, 40, 80, up to `maxTurns`). |
| `since` | Instead of `limit`: go back at least to the chain holding this `seq`, never beyond `maxTurns` or `maxPageBytes`. |
| `after` | A catch-up: the settled chains after the chain holding this `seq`, to the newest settled point (at most `maxTurns` turns and `maxPageBytes`). The response has `anchor` and no `carry`. `start` is `after + 1` when `after` was a settled point (a previous `end`) and larger when it was inside a chain: that gap tells a client its copy is not what the log says. Beyond the log counts as its end; nothing newer is an empty page. |

`limit`, `since` and `after` are exclusive (400 together). `before` goes with `limit` and `since` only.
