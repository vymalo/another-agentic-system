# After the answer to a hand-off

**What is written.** One `handoff_decided{decision}` event by the caller, in one commit with the key `handoff-decided:<n>`. Whoever decides first, person or timer, wins; the other gets `stale_handoff`. A `stop` is logged like an approval. A person's note is data in the log, never in a metric or a log line.

**What a client sees.** The `vymalo.handoff` card and the interrupt with reason `handoff` ([AG-UI binding](../agui/outbound-log-event-ag-ui-continued-2.md)). **The note is the member's text**: show it as plain text, never markup, a link or something to run. The interrupt's words hold member names only. A hand-off that no longer waits stays a card that says how it ended. The web draws four buttons ([the card](../team-web-v1/cards.md#the-hand-off-card)).

A decision that sends the hand-off on also starts the turns ([routing](../team-handoffs-v1/routing.md)). `vymalo.team` and `vymalo.member` label messages and offer members in a redirect ([team frame](../team-frame-v1.md)).
