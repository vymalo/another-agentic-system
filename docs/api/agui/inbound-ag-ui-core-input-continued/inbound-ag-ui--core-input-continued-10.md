# AG-UI binding: Inbound: AG-UI → core input (continued) (10 of 15)

[All parts](../inbound-ag-ui-core-input-continued.md)

On a run with no message to carry it (an action, a cancel, an attach), the member is checked for its shape. It is then ignored, with a warning.

| `RunAgentInput` / request | Core effect |
|---|---|
| `forwardedProps["vymalo.locale"]` (ADR 0085) on a run | The BCP 47 language tag of the interface the person reads, for the run's message: `"fr-FR"` (`null` or no member: none). Read on every run, so one that is not a tag is **400** before the stream (`vymalo.locale must be a BCP 47 language tag, for example en-GB`). It goes with the run's **message** (the one new message of the run, a stop included) and nothing else checks it: it is a **hint**, so there is no cap, no card read here and no refusal over it. It is sent to the agent when the card read again at the send lists `locale/v1` well formed, and dropped (the plain message) when it does not. **The log records it once**, on the `user_message` (`locale`, omitted when the run names none), so an export and a fork show it and a redelivery carries it; **no frame carries it and no activity is emitted for it**, so the interface shows nothing of it. On a run with no message to carry it (an action, a cancel, an attach) the member is checked for its shape and ignored with a warning. See [Locale](../locale/locale.md#locale) |
