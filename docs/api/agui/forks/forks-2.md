# AG-UI binding: Forks (2 of 13)

[All parts](../forks.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: forks
  [*] --> Copied: the parent's events 1..cut, as projected
  Copied --> Done: thread_forked (the open run is cancelled, the job and the catalog are forgotten)
  Done --> Queued: the next message (job n+1), or the replacing message of an edit
  Queued --> [*]: as for any thread
```

- **The marker** is a run of its own, `run-<seq of the thread_forked event>`, holding one `vymalo.fork` activity
  (`fork-<seq>`, not attributed to a subagent; [its content](../actions/vymalo-schemas.md#activity-contents)), the `STATE_SNAPSHOT` and the run's end.
  A screen draws it as a divider ("forked from …") and drops the run as it drops any run with nothing else in it.

- **`thread.forkedFrom`** (`{threadId, seq, kind}`, the shape of `Thread.forkedFrom`) is in every `STATE_SNAPSHOT` from the
  marker on, and not in the ones before it, which are the parent's. The parent is a thread of the same owner. The id stays
  in the snapshot when the parent is deleted later (the fork is whole); the resource API's `Thread.forkedFrom` then drops
  it, so a screen links to the parent only when the thread it holds still says it.
