# Thread tools: a person's own servers

Part of [attached servers](attached-servers-and-the-relay-slice-8.md).

Built ([ADR 0046](../../architecture/09-architecture-decisions.md), decisions 4 and 5). With `userToolServers.enabled` the relay also serves servers a person added (`POST /api/user-tool-servers`, [`chat.cstack`](../../../orchestrator/schema/chat.cstack)). Everything about attached servers holds except what changes here, all of it about trust: the URL is a stranger's, called with the person's credential.

![A call to a person's own server](own-server-flow.svg)

**What is attached.** A person's server has an id `u-` plus ten letters or digits. It attaches with `PUT /api/threads/{threadId}/tools` (or `vymalo.tools` at creation).

- It is accepted when the thread's owner owns it and it is `ready` (connected, permitted, not refused by today's egress lists). Otherwise the answer is **422**.
- Code `tool_server_needs_auth` means the person has something to do: no key or authorization, an ended one, or a disconnection.
- Code `tool_server_unavailable` means a cause outside them must clear: `tools.user.add` taken away, the egress lists, or no credentials kept.
- Four cases give the same 422 with no code and an unknown id's sentence:
  - a server not the owner's, and one that does not exist;
  - a malformed id, and a deployment with the feature off.

  So nothing says whether someone else has that id.
- The 16 per thread count both kinds.
- A fork keeps the servers its new owner owns and detaches the rest in its first events.

[On the endpoint](own-servers-endpoint.md), [when a call fails](own-servers-errors.md).
