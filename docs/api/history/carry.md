# Thread history: the carry

Part of [thread history pages](../history.md).

**9. Carry** is the initial state of the web's own folds, not a second rule. It is read off the frames the projector writes, never off the events. At each chain start the pass records how many usage frames and kept files it has seen. It also records how many runs have drawn something of the agent's. The carry of a page is those prefixes folded with the rules of `usage.ts`.

| Member | What | How the web uses it |
|---|---|---|
| `turns` | the runs before the page that drew something of the agent's (the web's `isAgentTurn`) | added to a turn's place, so "Turn 49" stays 49 when older pages load |
| `usage.tasks` | per A2A task: its latest totals plus the calls reported after them, per provider and model | each is a total covering no call of the pages held (`after: 0`), which a real `vymalo.usage_total` replaces |
| `usage.groups` | the calls of the agent, each sub-agent and each asked agent, apart, in the order they first spent | the base of the groups the ring's details list |
| `usage.latest` | the latest call of the thread's agent, as a `vymalo.usage` value without its path | what the ring fills with when no held call is the agent's |
| `files` | the kept files before the page, each hash once, in the order handed over, the newest 500 | unioned with the held turns' files, since an `Image` may name only a file the thread holds |

[What counts as the agent's turn](carry-turns.md).
