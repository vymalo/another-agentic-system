# Signed requests to a tool server (v1): Time: Security notes

Part 13 of [Signed requests to a tool server (v1): Time](time.md).

## Security notes

- **What it gives.** Authenticity of the orchestrator (a key only it holds), integrity of *this* request (method, path, body), the
  identity of the person and the conversation as the orchestrator asserts them, and a bounded replay window with single use
  when the server records the `cti`. It is not encryption: the transport is `https`, and a deployment sends a signed server's traffic
  over anything else only on a development stack.
- **What it does not give.** It does not make the owner's identity true: the orchestrator is the one that authenticated the person
  ([ADR 0033](../../architecture/09-architecture-decisions.md)) and the tool server trusts its key to say so. A key that
  leaks lets its holder name any owner on that server for as long as the key is pinned: scope one key to one server, keep it by
  reference in a secret store, rotate it, and let the server's own policy for the owner be as strict as it would be for the person.

Next: [part 14](time-14.md).
