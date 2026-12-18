# Commands

Contract: [`commands-v1.md`](../../commands-v1.md) (ADR 0079), with the card, the two invocation forms and the expansion.

- **In.** Nothing: no `forwardedProps` member and no new message field. A command is the **text** of the message (`/name <arguments>`); the orchestrator logs it and sends it as typed. The text form needs no activation.
- **Log.** `user_message.text` as sent, the invocation included. The agent's expansion is the agent's and not in the log; an export shows `/name <arguments>`.
- **Out.** Nothing: no `vymalo.command` member, because the text already says it.
- **Capabilities.** `custom[".../commands/v1"]` ([capabilities](../share/capabilities-extensions.md)): the commands as `{name, description, argumentHint?}`, none when the card lists none or lists it badly. The web draws its `/` menu from it, and none without it.
