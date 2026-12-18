# AG-UI binding: Inbound: AG-UI → core input (continued) (12 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

## An agent that is asleep

An agent whose deployment scales to zero while it is idle is **woken** by the platform (a held request or a `503` with
`Retry-After`, the platform's plan for sleep when idle, [plat#83](https://github.com/vymalo/another-agentic-platform/pull/83);
[ADR 0096](../../../architecture/09-architecture-decisions.md)). The
**stream is unaffected**: it is a projection of the log, so a client's connection stays open and simply has no new events
while the agent is at zero. What a client sees is what a **dispatch** is doing.
