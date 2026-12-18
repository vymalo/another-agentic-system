# AG-UI binding: Inbound: AG-UI → core input (continued) (5 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

## Sending while an agent works

*Built 2026-10-02 (plan 11, PR-12, [ADR 0036](../../../architecture/09-architecture-decisions.md)).* A person can write
while the agent works. The consumer posts the message as a run like any other and says how it is delivered in
`forwardedProps["vymalo.send"]`: `"steer"` (Send) or `"interrupt"` (Stop & send). The core logs the message at once with
`delivery: steer` or `delivery: interrupt` (it decides; the consumer only asks), and the projection treats **every**
`user_message` that arrives inside an open run alike (the MCP surface's too): the open run ends and the message opens its own.
