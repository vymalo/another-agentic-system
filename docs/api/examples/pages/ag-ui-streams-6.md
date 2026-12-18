# Golden event transcripts: AG-UI streams, part 6

Part 6 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

The `fork.agui.json` and `fork-blocked.agui.json` goldens are the forks a viewer reads ([`../agui.md`](../../agui/forks.md#forks), ADR 0029): the
parent's frames up to the cut, with the parent's ids and resume points (`run-1`, `evt-1` … `id: 5`), then **the marker as a run of
its own** (`run-<seq of thread_forked>`: `ACTIVITY_SNAPSHOT` `vymalo.fork` with the id `fork-<seq>`, a `STATE_SNAPSHOT` that says `done` and
`thread.forkedFrom`, `RUN_FINISHED` success), then the fork's own life: its first snapshot says `jobNumber: 2` and `forkedFrom`, and every
snapshot after the marker does. The copy's snapshots, before the marker, do not. The reference client's `expected/fork.json` shows the
last state it holds: three runs (the parent's, the marker's, the fork's), the marker among the messages as an activity.

Next: [part 7](ag-ui-streams-7.md).
