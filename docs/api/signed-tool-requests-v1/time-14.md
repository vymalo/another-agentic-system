# Signed requests to a tool server (v1): Time, part 14

Part 14 of [Signed requests to a tool server (v1): Time](time.md).

- **No bearer, no shared secret.** There is nothing to copy out of the orchestrator's logs and replay after a minute, and nothing a tool
  server holds that lets it speak *as* the orchestrator to another server: it pins a public key.
- **Untrusted answers.** What the server answers is untrusted text, as before ([`thread-tools-v1.md`](../thread-tools-v1.md)).
- **Out of scope here.** The static bearer of A2A agents and the HMAC thread-tools token (an agent calling the orchestrator) are
  unchanged; so is who may reach which route of the orchestrator ([ADR 0080](../../architecture/09-architecture-decisions.md),
  "What is not decided here").

Next: [How this page is kept true](time-15.md).
