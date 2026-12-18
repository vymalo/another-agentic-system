# Signed requests to a tool server (v1): Time, part 4

Part 4 of [Signed requests to a tool server (v1): Time](time.md).

| # | Check | Detail |
|---|---|---|
| 7 | The owner | map `owner` to the server's own account for that person and apply **its own** policy to what the call asks. An owner the server does not know, or is not allowed to serve, is `403` |

`thread` is available to the tool after 7 (for audit, idempotency keys, tools scoped to a conversation). Remember that
**a key holder can name any owner**: the server must not give the orchestrator's key more reach than it would give the orchestrator.

Next: [On cratestack](time-5.md).
