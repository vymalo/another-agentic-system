# Locale: who does what

Part of [A2A extension: locale (v1)](../locale-v1.md).

![One message's locale](flow.svg)

| Part | Does |
|---|---|
| **Client** | Sends the interface's tag with every message: `forwardedProps["vymalo.locale"]` on a run. Never one it invented. The web sends `document.documentElement.lang`, and only when it is a tag the orchestrator accepts; any other `lang` sends nothing, rather than risk a **400** that holds the person's words back. Draws the answer as text and Markdown, and keeps every high-risk string its own ([section 7](6-the-orchestrator.md#7-security)). |
| **Orchestrator** | Checks that it is a tag (**400**). Carries it on the message and records it on the `user_message`: the log is the state, so the hint replays. Projects nothing of it. Activates the extension only for an agent whose live card, read for that call, lists it well formed. |
| **Agent** | Lists the extension, with the language it writes in by itself when it has one. Answers in the hint's language when it can, in the person's language, else its own default. Says which when it matters. |
