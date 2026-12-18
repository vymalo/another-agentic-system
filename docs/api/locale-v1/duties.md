# Locale: the agent's duties

Part of [A2A extension: locale (v1)](../locale-v1.md).

## 5. The agent's duties

1. Answer in the language the person reads: the person's words, then the hint, then the default.
2. Keep the interface's strings out of it. Nothing the model writes becomes a **high-risk string** of the client (a trusted component's label, a payment's words, a consent's text): those are the client's own ([section 7](6-the-orchestrator.md#7-security)).
3. Say which language it used when it is neither the person's nor the interface's. There is no metadata echo.
