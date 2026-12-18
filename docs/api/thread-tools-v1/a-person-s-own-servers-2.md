# A2A extension: thread tools (v1): A person's own servers, part 2

Part 2 of [A2A extension: thread tools (v1): A person's own servers](a-person-s-own-servers.md).

**What is attached, and by whom.** A person's server has an id of the form `u-`. Ten letters or digits, and is attached with `PUT /api/threads/{threadId}/tools` (or `vymalo.tools` at creation) like any other. It is accepted when **the thread's owner owns it**. It is `ready` (the status the picker shows: connected, permitted, and not refused by today's egress lists), else a **422**. With the `code` `tool_server_needs_auth` when the person has something to do (no key or authorization yet, an ended one, a disconnection). `tool_server_unavailable` when a cause outside them has to clear (the permission `tools.user.add` taken away, the egress lists, a deployment that keeps no credentials). A server that is not the owner's, one that does not exist. A malformed id and a deployment with the feature off are the same 422. With no code and the sentence of an unknown id, so the answer does not say whether somebody else has a server by that id. Attaching asks the credential broker for nothing.

Next: [part 3](a-person-s-own-servers-3.md).
