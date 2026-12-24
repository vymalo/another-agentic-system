# Searching a person's own threads (v1)

- **Status:** [ADR 0067](../architecture/09-architecture-decisions.md) (wave 1, slice 7); [ADR 0068](../architecture/09-architecture-decisions.md).
- **Covers:** the route [`searchThreads`](../../orchestrator/schema/chat.cstack) (`POST /api/search/threads`) and the rules that make **every server and client agree on threads, snippets, offsets and order**. Implemented by [`orch_core::search`](../../orchestrator/crates/core/src/search.rs) and [`web/mock/search.ts`](../../web/mock/search.ts).
- **Also over MCP:** the tool `search_threads` of `/mcp` takes the same members and gives the same page ([reference](../../orchestrator/crates/surface-mcp/docs/threads.md)).
- **Vectors:** [`examples/thread-search/`](examples/thread-search/), read by tests.

A person searches **their own threads only** ([ADR 0039](../architecture/09-architecture-decisions.md)). It needs `thread.read`. Hits are a subset of what [`listThreads`](../../orchestrator/schema/chat.cstack) lists for the same `archived` and `branches`.

## More

- [Constants](thread-search-v1/constants.md), [words](thread-search-v1/words.md), [searched](thread-search-v1/searched.md), [query](thread-search-v1/query.md)
- The result: [result](thread-search-v1/the-result.md), [seq](thread-search-v1/seq.md), [snippet](thread-search-v1/the-snippet.md), [boundaries](thread-search-v1/snippet-boundaries.md)
- Errors: [limits](thread-search-v1/limits-and-errors.md), [statuses](thread-search-v1/error-statuses.md), [order](thread-search-v1/error-order.md), [limitations](thread-search-v1/limitations.md)
- [Operating](thread-search-v1/operating-a-server-the-orchestrator.md), [cost](thread-search-v1/operating-fold-and-cost.md), [recipe](thread-search-v1/client-recipe.md)
