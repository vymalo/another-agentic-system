# AG-UI binding: Inbound: AG-UI → core input (continued) (5 of 15)

[All parts](../inbound-ag-ui-core-input-continued.md)

| `RunAgentInput` / request | Core effect |
|---|---|
| `forwardedProps["vymalo.fork"]` (ADR 0042) on a run | `{from, after}`: the run **creates** its thread as a fork of the thread `from` (a UUID), cut at the end of the turn that holds the event `after`, and its message is the fork's first. Read on every run, so one that is not exactly those two members (a UUID and an integer) is **400** before the stream, and so is one that comes with `vymalo.gate` or `vymalo.tools` (a fork has the deployment's gate and its parent's tools, ADR 0029). `vymalo.mentions` and `vymalo.uiCatalog` apply to the message. A thread that exists already is the **replay** when it is the fork this request made, else **409**. See [A fork made with its first message](../forks/a-fork-made-with-its-first-message.md#a-fork-made-with-its-first-message) A `from` that is the thread of a child session (ADR 0072) is **422** `child_thread`, as for `forkThread`; so is a run on a child's own thread (a message, a steer or an action), which S3 opens. |
