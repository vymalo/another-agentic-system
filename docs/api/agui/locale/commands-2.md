# AG-UI binding: Locale (6 of 14)

[All parts](../locale.md)

- **In:** nothing. There is no `forwardedProps` member and no new message field: a command is the **text** of the message the person
  sends (`/name <arguments>`), and the orchestrator logs it and sends it as typed. The text form needs no activation, so the
  orchestrator activates nothing for this extension.
- **Log:** `user_message.text` as the person sent it, the invocation included. The expansion the agent made of it is the agent's and
  is not in the log; an export shows `/name <arguments>`.
- **Out:** nothing of the command on the stream. A `TEXT_MESSAGE_START` of the person's message shows its text; there is no
  `vymalo.command` member, because the text already says it.
- **Capabilities:** `custom["https://agents.vymalo.com/a2a/extensions/commands/v1"] = {commands: [{name, description,
  argumentHint?}]}` while the live card lists the extension with well-formed `params`, sorted by name, a hint only where the card
  has one, and **no key** for a card that lists none or lists it badly (see [Capabilities document](../reading-a-shared-thread/capabilities-document.md#capabilities-document)). The web
  draws its `/` menu from it, and draws none without it.
