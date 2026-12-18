# A2A extension: thread tools (v1): Attached servers and the relay (slice 8), part 15

Part 15 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

| Situation | The agent gets | Step |
|---|---|---|
| The result is over 256 KiB | the content cut, with a note appended | `completed` |
| The agent cancels the call or drops the connection | the upstream call is dropped | `canceled` |

A server that the deployment no longer lists, or whose credentials were rotated, fails like the rows above: the thread keeps
the attachment, and the failure names the server, never a credential.
