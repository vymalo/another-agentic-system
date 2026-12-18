# Projects (v1): Errors, and which wins, part 6

Part 6 of [Projects (v1): Errors, and which wins](errors-and-which-wins.md).

`null` is refused for every member (as in [`prompts-v1.md`](../prompts-v1.md)). To remove a default agent a client sends `defaultAgent: ""` to `updateProject`, which means none (*proposed*). **Every answer under `/api/projects` carries `Cache-Control: no-store`**, errors included.

Next: [Limitations (what this is not)](errors-and-which-wins-7.md).
