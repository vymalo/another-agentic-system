# Searching a person's own threads (v1)

- **Status:** contract for [ADR 0067](../architecture/09-architecture-decisions.md) (wave 1, slice 7), decided by [ADR 0068](../architecture/09-architecture-decisions.md).
- **Covers:** the route [`searchThreads`](../../orchestrator/schema/chat.cstack) (`POST /api/search/threads`) and the rules that make **every server and client agree on the same threads, snippets, offsets and order**. [`orch_core::search`](../../orchestrator/crates/core/src/search.rs) (Rust) and [`web/mock/search.ts`](../../web/mock/search.ts) (TypeScript) implement this page.
- **Vectors:** [`examples/thread-search/`](examples/thread-search/). Tests of the Rust core, the Rust API and the mock read them, and hold this page's numbers to the code.

A person searches **their own threads and nobody else's** ([ADR 0039](../architecture/09-architecture-decisions.md)). The route needs `thread.read`. What it finds is a subset of what [`listThreads`](../../orchestrator/schema/chat.cstack) lists for the same `archived` and `branches`. The server enforces this.

## More

- [Constants](thread-search-v1/constants.md)
- [Words and keys](thread-search-v1/words.md), [what is searched](thread-search-v1/searched.md)
- [The query and when a document matches](thread-search-v1/query.md)
- [The result, snippet, limits](thread-search-v1/the-result.md#the-result), [client recipe](thread-search-v1/client-recipe.md#client-recipe)
