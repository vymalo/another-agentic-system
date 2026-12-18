# A2A extension: thread tools (v1): The message: The `person` member

Part 8 of [A2A extension: thread tools (v1): The message](the-message.md).

### The `person` member

*Built 2026-10-17* ([ADR 0026](../../architecture/09-architecture-decisions.md),
the owner's decision with adam-rs ADR 0036, the bullet "Decided, a follow-up" under its "Amended 2026-10-17 (an asked agent)":
*verified 2026-10-17*, adam-rs `main` at `a3c3f01`). The message of an **asked** agent
([`ask_agent`](ask-agent.md#ask_agent), `caller = ask:<n>`) also says what the person said in the thread:

```json
{"https://agents.vymalo.com/a2a/extensions/thread-tools/v1": {
  "url": "https://orchestrator.example/thread-tools/1b4e28ba-2fa1-11d2-883f-0016d3cca427/mcp",
  "token": "<the JWT>",
  "expiresAt": "2026-10-17T14:00:00Z",
  "person": {"said": ["Set up acme/widgets for me, branch main", "yes, go ahead"], "omitted": 3}
}}
```

Next: [part 9](the-message-9.md).
