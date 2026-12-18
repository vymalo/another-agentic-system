# Thread tools: the provider seam

Part of [the tools](the-tools.md).

The seam is `ThreadToolProvider` in `orch-surface-thread-tools`, added by the binary. A provider gets, per request:

- the thread's owner and the verified claims (thread, job, agent, caller, depth).
- the request's `_meta`, a progress sink and a cancellation token.

A name a built-in or earlier provider already has is left out of the listing. A provider slow to list leaves its tools out rather than failing the listing. Built-in tools are cut off after 30 seconds. A provider bounds its own calls, since `ask_agent` may run much longer.
