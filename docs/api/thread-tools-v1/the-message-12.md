# A2A extension: thread tools (v1): The message, part 12

Part 12 of [A2A extension: thread tools (v1): The message](the-message.md).

- **Which origins.** `Origin` has two values and both are a person's: `agui` (the chat) and `mcp` (a program holding the
  person's token). An `mcp` message is written by a program holding the person's token, often a model-driven client (Claude
  Code, opencode): it is the **token, not the hand, that makes a message the person's**, and that is the rule the addressed
  agent already lives under (adam-coder counts a repository named to it over MCP as the person's), so the same rule holds
  here. A webhook writes no `user_message` (it writes a `ci_result`), so nothing is left out today; an origin added later
  that is not a person's is left out by `Origin::is_person` in the core, which the match forces a decision on.

Next: [part 13](the-message-13.md).
