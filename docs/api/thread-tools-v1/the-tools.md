# A2A extension: thread tools (v1): The tools

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## The tools

`tools/list` answers the **built-in** tools first and then those of each **provider**, in a fixed order, computed per
request (the endpoint holds no state, so a server attached a moment ago is listed on the next request).
`tools/call` offers the name to the built-ins and then to the providers in that order; the first that owns it answers,
and a name nobody owns is the JSON-RPC error `-32602` (unknown tool). The built-in set is a closed enum
([ADR 0004](../../architecture/09-architecture-decisions.md)); providers are chosen when the binary is built and by
configuration ([ADR 0009](../../architecture/09-architecture-decisions.md)), never loaded at run time.

Next: [part 2](the-tools-2.md).
