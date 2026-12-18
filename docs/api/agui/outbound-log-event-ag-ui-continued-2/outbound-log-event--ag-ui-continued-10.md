# AG-UI binding: Outbound: log event → AG-UI (continued) (10 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `handoff_decided{decision}` (`approve`, `edit{note}`, `redirect{to}`, `stop`, `auto`, `expired`) | The hand-off that waited was answered by the person, or by its timer. The event's actor says which | The same card again (`replace:true`) with `state` `approved`, `edited`, `redirected`, `stopped`, `auto` or `expired`, the `decision`, and for an edit its `note` and for a redirect its `to`. The pending interrupt ends and the thread leaves `blocked` as it does when a person answers: the run stays open until the `thread_state` of what the decision started. A decision with no hand-off waiting says nothing. A message of the person while a hand-off waits ends it too: the card says `state:"superseded"` in the run that message opens |
