# A2A extension: thread tools (v1): Attached servers and the relay (slice 8), part 5

Part 5 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

The picker reads
  [`GET /api/tool-servers`](../../../orchestrator/schema/chat.cstack) (`listToolServers`): id, name, description, icon and the agents it is for, never
  a URL or a credential. A person's own server also has `status`, `reason` and `authKind` ([`userToolServers`](../config/usertoolservers.md#usertoolservers)). A thread that is not the caller's is a 404, whatever their roles
  ([ADR 0039](../../architecture/09-architecture-decisions.md)); a role without `thread.write` gets a 403 `forbidden`. A server a deployment stops listing stays attached to the threads that have
  it, is not told to the agent and can be detached.
- **Icons are `data:` URIs from the configuration only.** The relay never fetches an icon from a URL and drops the icons an
  upstream server offers (open question 38); the screen draws a `data:` icon and a generic one otherwise.
- **Credentials** live in the orchestrator's configuration and environment, by reference, and appear in no A2A message, no
  event, no outbox row and no log line. The upstream sees `Authorization: Bearer …` only on the orchestrator's own request.

Next: [The tools on the endpoint](attached-servers-and-the-relay-slice-8-6.md).
