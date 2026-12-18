# Access tier: 7. Checks

Part of [access tier (v1)](../access-tier-v1.md).

The web sends the choice on the run that carries the message: `forwardedProps["vymalo.tier"] = "plan"` ([`agui.md`](../agui/reasoning/inbound-ag-ui--core-input.md#inbound-ag-ui--core-input)). `null` or absent: nothing written or activated. Before anything is written the orchestrator checks, in this order, reading the card once:

| Check | Refused as |
|---|---|
| The member is a string, one of the four | **400** |
| The person's roles allow the tier ([roles](roles.md)) | **422** "the tier 'bypass' is above what your role allows" |
| The live card lists the extension and its `tiers` contain it | **422** "this agent does not take the tier 'plan'" |
| The card cannot be read | **503**, `Retry-After: 5`; nothing written |

A tier is never silently dropped: that would run the agent at its default, perhaps `auto`, for a person who asked for `plan`.

A run with no message to carry the tier (a cancel, an attach) is checked for shape and the member is ignored with a warning. An A2UI action names none and continues the job's.

A tier that passes is stored as sent in `user_message.tier` and projected as `TEXT_MESSAGE_START.metadata["vymalo.tier"]`, so a reload and another tab show it. It is the tier the message was sent under: named, decided or inherited.

`POST /api/threads/{id}/fork` takes `tier` for the first message and for an edit, checked like a run's (400 without `text`). An edit that names none keeps the replaced message's tier.
