# A2A extension: thread tools (v1): The tools, part 7

Part 7 of [A2A extension: thread tools (v1): The tools](the-tools.md).

The seam is built (`ThreadToolProvider` in `orch-surface-thread-tools`, added to the surface's configuration by the
binary): a provider gets, for each request, a context with the thread's **owner**, the verified **claims** (thread, job,
agent, caller, depth), the request's `_meta`, a sink for progress notifications and a cancellation token. A provider
that offers a name a built-in tool, or an earlier provider, already has is left out of the listing (the first owner
keeps it), and a provider that is slow to list leaves its tools out rather than failing the listing. The built-in tools
are cut off after 30 seconds; a provider bounds its own calls, because a tool such as `ask_agent` may run much longer.

### `get_ui_catalog`

Returns the thread's current UI catalog ([`ui-catalog-v2.md`](../ui-catalog-v2.md)): the newest version the thread
recorded, as the v2 document the screen sent. The agent calls it when its copy may be stale (a message whose digest it
does not hold, a restart) and when it was told `inline: false`. The tool's own input and output do not change with
`ui-catalog/v2`, so this extension stays v1.

Input:

Next: [part 8](the-tools-8.md).
