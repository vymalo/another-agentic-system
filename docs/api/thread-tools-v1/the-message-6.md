# A2A extension: thread tools (v1): The message, part 6

Part 6 of [A2A extension: thread tools (v1): The message](the-message.md).

- It is a **hint for the model's instructions** ("a web search is attached"), **not the list of tools**: `tools/list` is the
  truth, computed for each request, so a server attached after the message was sent is listed from the next request on and
  one detached is gone.
- It is the servers attached to the thread **at the moment of the send** that the thread's agent may use (a server whose
  `agents` list leaves the agent out is never attached to its threads, and is left out here too), at most 16, in the order
  of their ids, and **omitted when there are none**. A thread with servers attached and an agent whose card lacks the
  extension gets nothing, and the screen says so before the person sends (ADR 0024).
- It carries **never a URL, a header or a credential**: the agent reaches a server only through the endpoint.
- An asked agent ([`ask_agent`](ask-agent.md#ask_agent)) gets `attached` for the servers allowed for **it**.

Next: [part 7](the-message-7.md).
