# Model relay: 8. The orchestrator and the web

Part of [model relay (v1)](../model-relay-v1.md).

The pick is [`model-pick/v1`](../model-pick-v1.md)'s, in every respect: the member `forwardedProps["vymalo.model"]`, the chip, the checks and the refusals. The web needed no change.

An agent that takes its model from the relay offers the relay's models, not its card's own. They are already cut to the person's roles. So the listing of the agents names them, and the chip shows them.

| Check, before anything is written | Refused as |
|---|---|
| The person's roles allow the model (`auth.roles.<role>.models`, absent: all) and the relay serves it | **422** |
| It is not one of [the person's own models](../model-pick-v1/own.md): their key is not the relay's | **422** |
| The card can be read | **503**, retryable |

At the send the dispatcher reads the card again. If it no longer lists the extension, the job fails and nothing is sent. The models the roles allowed are pinned on the message, so a role that changes applies from the next one.
