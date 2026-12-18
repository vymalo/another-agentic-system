# AG-UI binding: Inbound: AG-UI → core input (continued) (10 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

- **A signed message and a stop** ([ADR 0087](../../../architecture/09-architecture-decisions.md),
  amended 2026-11-28). A signature covers one message, so it is never joined to another. While a stop holds a message, a
  further message of either kind (`steer` or `interrupt`) is refused with **409** `code: stop_pending` before the stream,
  and nothing is written, when the held message or the new one is signed. The consumer sends it again, signed anew if it
  must be, once the held message is no longer waiting. Two unsigned messages are joined as before. A retry of the
  request that is held is not refused: it attaches, as any retry does.

- **A message while the work is verified** (`verifying`) is not a steer (nothing runs; the core logs no `delivery`): it still ends
  the run and opens its own, and abandons the verification as before.
