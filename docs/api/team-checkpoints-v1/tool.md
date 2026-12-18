# The checkpoint tool

| | |
|---|---|
| Name and input | `checkpoint`, `{reason}`: a string, not blank, at most 512 bytes (a longer one is cut) |
| Result | `{asked: true, checkpoint: n}`, `n` being the number in [Answering a checkpoint](answering.md) |
| Offered | to the agent the conversation is addressed to (`main`), on a team thread, for the job the token names, while exactly one member of that agent runs a turn outside a fan-out |
| A call not offered | a result with `isError` that says why, never `-32602`: `no member of yours has a turn running`, `this conversation has no team`, or a fan-out |

The tool's face is `TeamTools` in `orch-surface-thread-tools`, a provider the binary adds beside `ask_agent`. The endpoint's guard accepts a token only for the thread's addressed agent. A member of another agent cannot call the tool until the dispatcher slice mints tokens for members.
