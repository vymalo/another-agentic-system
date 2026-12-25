# Reading the answer reports in the chart

`orchestrator.internal.reportReader` names the one service that may [list the answer reports and open one](../../docs/api/answer-reports/service.md). It is on the internal port, which no edge serves. Off by default.

| Value | Renders |
|---|---|
| `tokenProperty` | `server.internal.reportReader`, a file. At least 32 bytes, not another caller's |
| `namespace`, `matchLabels` | The NetworkPolicy's rule for the internal port. An empty selector stops the render |

It needs `orchestrator.internal.enabled` and an image that knows the key. An older image exits with 78.

Add the property to the AWS secret first. An ExternalSecret that asks for a missing property stops the whole Secret from syncing.

Layer `tests/internal.values.yaml` and `tests/report-reader.values.yaml` to try it.
