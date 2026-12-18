# The orchestrator's configuration file: Every key (continued) (7 of 10)

[All parts](../every-key-continued-3.md)

- `search` is **not configuration**: it is the capability of the build ([ADR 0068](../../../architecture/09-architecture-decisions.md), [ADR 0067](../../../architecture/09-architecture-decisions.md) rule 3). Its presence says this orchestrator serves `searchThreads`
  ([`thread-search-v1.md`](../../thread-search-v1.md)); an older one leaves it out and a client then offers no search box. `maxQueryLength` and `maxTerms` are what the server enforces.

- `prompts` is **not configuration either**: it is the capability of the build ([ADR 0070](../../../architecture/09-architecture-decisions.md)). Its presence says this orchestrator serves the prompt library
  ([`prompts-v1.md`](../../prompts-v1.md)); an older one leaves it out and a client then offers no library. There is no switch to turn it off. `limit` (prompts per person and per page), `maxVariables`,
  `maxBodyBytes` and `maxRenderedBytes` are what the server enforces.
