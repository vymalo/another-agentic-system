# Golden event transcripts: AG-UI streams: Run responses

Part 15 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

### Run responses

[`agui/run-<name>.agui.json`](../agui/) is what the **run route** (`POST /agui/agents/{agentId}`, see
[`../agui.md`](../../agui/run-binding.md#run-binding)) answered for each scripted behaviour, over real HTTP, in the same
frame format: the **requester's** projection, so the user messages the request itself carried are not
sent back. A scenario with two POSTs (`run-ask`: the question, then the answer as a `resume`) is the
responses in order, one run each. The consumer's thread id is `<thread-id>`; its message and run ids
(`msg-1`, `run-1`, `run-2`) are as it sent them.

Next: [part 16](ag-ui-streams-16.md).
