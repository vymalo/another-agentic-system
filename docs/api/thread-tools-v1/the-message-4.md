# A2A extension: thread tools (v1): The message, part 4

Part 4 of [A2A extension: thread tools (v1): The message](the-message.md).

**An ask is never sent without the grant** (*2026-10-17*, [ADR 0026](../../architecture/09-architecture-decisions.md)). The rule above has one exception: a message whose grant names an asked agent (`caller = ask:<n>`). To a card that lists the extension, is sent with the grant or not at all. When no token can be minted, the adapter sends nothing and answers `NotSent`. One case is a mint error, which is a bug. The other is a worker replica started from a configuration that omits `threadTools` while the control plane still serves the endpoint. The configuration is both-or-neither for every role. The tool `ask_agent` exists only on that endpoint. So a deployment with no issuer anywhere has no asks to send. The ask fails at once, with `ask_finished.error` "the ask was not sent. No thread-tools token could be minted (no issuer is configured)" (or the mint error in the parentheses), no task starts and the job goes on. The reason is that the asked agent reads `caller` from the token to know that an agent asked it. Adam-coder asks nobody for consent in such a run. Without the token it would take the ask for a person's.

Next: [part 5](the-message-5.md).
