# Thread search: folding changes, old logs and cost

Part of [searching a person's own threads (v1)](../thread-search-v1.md).

**A change to the folding rules** (the fold itself, or a dependency whose Unicode tables it reads) raises `orch_core::search::FOLD_VERSION`.

- A thread stored under another version is unindexed and not found at all, so old keys never meet new queries.
- Its next commit, or `search backfill`, indexes it again from the start. `search backfill --rebuild` does it for every thread.
- A failing `fold.json` vector after a dependency bump means: raise the version.

**A long old log.** A commit to a thread the index is behind catches up at most 500 older events besides its own. It moves the watermark only as far as it got, never past a gap. Until it is caught up, the thread is found only for what is indexed: title, description, the caught-up messages and the messages since. It is never a wrong hit.

**Cost.** One search is one transaction with one 2-second budget for all its statements. A process runs at most 8 searches at once, for everybody. What is not bounded is the cost of a prefix term over a very large shared index (one index spans every person). See [ADR 0068](../../architecture/09-architecture-decisions.md) for what follows if that is too slow.
