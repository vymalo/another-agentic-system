# A2A extension: thread tools (v1): The message, part 7

Part 7 of [A2A extension: thread tools (v1): The message](the-message.md).

*Built and tested (2026-10-02):* the dispatcher reads the thread's set when it **sends** (a retry sends what is attached
at the retry, and a server attached or detached between two messages is told or dropped by the next one), keeps those
the deployment lists for the thread's agent (a server it no longer lists is not told) and puts them in the grant; the A2A
adapter writes `attached` only into a message that carries the grant, so a card without the extension, an adapter without
keys and a request without a grant (the verifier's) get exactly the message they got before. The thread's agent in the
orchestrator's end-to-end tests is one whose card lists the extension (told) and one whose card does not (not told, the
message untouched). *(When this paragraph was written the relay was not built, so the endpoint listed `get_ui_catalog` and `turn_output` whatever was
attached. The relay is built, 2026-10-02: see below.)*

Next: [The `person` member](the-message-8.md).
