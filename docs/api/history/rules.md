# Thread history pages: Rules

This page is part of [Thread history pages](../history.md).

## Rules

1. **Pages tile a replay.** Let *S* be the frames of a connect stream that holds no live text (a replay: its overlay is empty) over a **fixed
   `ThreadMeta`**, from the first event. For any thread, `limit` and chain of `before`, the pages in order of `start` concatenate to *S* cut at the
   newest page's `end`, nothing added, dropped or moved. This is the test, on every golden of [`examples/`](../examples/README.md) and on generated logs.
2. **Why not "every stream", and why a fixed meta.** Two things make a live stream differ from a page. (a) `LiveOverlay::logged`
   (`orchestrator/crates/agui-projection/src/live.rs`) rewrites the frames of the log while a reply is being written: the final message of a live
   message loses its `TEXT_MESSAGE_START`, its `CONTENT` carries only the words not yet said, and a given-up message is renamed `<id>~final`. Those
   frames are right for a screen that holds the draft and wrong for anything stored. (b) The projector is built from the thread's *current* title,
   description, target and gate (`meta_of` in `surface-agui/src/run.rs`), and the snapshots before the first title or description event say those;
   a description is rewritten after every job. So **a client stores only what a page returned, never what a stream wrote after it caught up**, and
   takes the title, the description and the share from the resource and from the frames after its cursor, never from stored frames.
3. **A page is a fold of the log up to `end`**, from the first event, by the same `Projector`. It costs a connect's read and fold on the orchestrator
   *every time*: a page of older turns folds the whole prefix again (up to the chain that holds `before`, and not beyond), so reading back through a
   thread of *L* events in pages of *p* events costs *L²/p* (ADR 0059, decision 4). A checkpoint of the projector would save the fold, and the
   projector holds every message id, text record and run id it has seen, which is why this design has none. **The cost-lowering option built is the
   web's: pages that grow** (20, 40, 80, up to `maxTurns`), which makes the sum *L log L*. Measured on a thread of 12 000 events
   (`tests/history_cost.rs`, release, a shared 4-core machine): the newest 12 turns fold in 49 ms; reading the thread back to its start costs 306 000
   events folded in 1.28 s in pages of 20, and 85 000 events in 0.41 s in growing pages ([ADR 0059](../../architecture/09-architecture-decisions.md)).
4. **Cut.** The server folds, closes a chain buffer at each settled point, and keeps the last `limit` turns' worth of buffers (a ring, plus one turn
   for a chain that is still open, and at most 512 chains for a thread with no person's message). When the bytes of the frames exceed
   `server.history.maxPageBytes` it drops the oldest **chains** until they fit (a catch-up, which must start where it was asked to, drops the
   newest), which includes the chains between turns, so a thread with no person's message (a webhook, a CI-driven thread) is bounded too. **The newest
   chain is never dropped**: a single chain larger than the cap is returned whole. A page is cut at chain starts only. The cap is applied **as the fold goes**, on a running
   total of what the ring holds, so the fold holds at most the cap, the turn it cuts through and the chain being written (`History::peak_bytes`); the page is the one the end of the
   read would have made, a capped page being the newest part of the uncapped one.
5. **Self-contained.** A page may say again an activity that an older page first said, only as a snapshot that **replaces** it (`replace: true`): an
   A2UI surface keeps the id `a2ui-<seq of its first event>` and is snapshotted whole by every later event that touches it until a new job clears it
   (`Projector`, `surfaces`, `forget_job`); the `vymalo.step`, `vymalo.check` and `vymalo.ask` cards do the same inside a job. No other id may repeat
   across pages. The test lists, for every golden and generated log, each id a page says that an older page said first, and fails on any that is not a
   replacing snapshot. A client that merges pages must keep the **newest** copy of such an id.
6. **`end` is a settled cursor.** `Last-Event-ID: <end>` on `connectThread` gives the rest, with no run to reopen. A client that wants a run in
   progress asks the stream, which says it in full from its `RUN_STARTED`.
7. **Versions.** `projection` is an integer in `orch-agui-projection` (`PROJECTION_VERSION`). It rises whenever the frames written for an event already in a log could change
   (a new activity, another id rule). A table in the repository (`orchestrator/crates/agui-projection/tests/projection-digests.txt`) pins, **per golden, over a fixed `ThreadMeta`**, the SHA-256 of its frames, and the table's
   first line is the version; a test fails when an existing line differs from the frames, a new golden adds a line and changes nothing else, and a CI
   check (`cargo xtask check projection-digests`, in `orchestrator.yml`) fails a change to an existing line that does not also raise the version. A client that stored frames of another version discards them
   ([ADR 0060](../../architecture/09-architecture-decisions.md)).
8. **The anchor** of a catch-up is what makes a stored copy checkable: the log of a thread restored from a backup and then written to again can reach
   a `lastSeq` above a copy's last event while telling a different story. The copy keeps the `runId` of its last settled run, and a catch-up whose
   `anchor.runId` is not that one drops the copy.
9. **Carry** is the initial state of the web's own folds, not a second rule. It is read off the **frames** the projector writes (the web folds those same frames),
   never off the events: the pass records, at each chain start, how many usage frames and kept files it has seen and how many runs have drawn something of the agent's,
   and the carry of a page is those prefixes folded with the rules of `usage.ts`. Its members:

   | Member | What | How the web uses it |
   |---|---|---|
   | `turns` | the runs before the page that drew something of the agent's (words, reasoning, a step, an artifact, a check, a CI report, a rework, an action, an ask, a surface, an error, a status that is not `completed` or `input_required`; not the job marker, a fork's divider or a tools card): the web's `isAgentTurn` | added to the place of a turn among the ones held, so "Turn 49" stays 49 when older pages load |
   | `usage.tasks` | per A2A task: its latest totals plus the calls reported after them (all its calls while it has none), per provider and model | each is held as a total that covers no call of the pages held (`after: 0`), which a real `vymalo.usage_total` of the task replaces |
   | `usage.groups` | the calls of the agent, of each sub-agent and of each asked agent, apart, in the order they first spent: `kind`, `name`, `calls` and the counts | the base of the groups the ring's details list |
   | `usage.latest` | the latest call of the thread's agent, as a `vymalo.usage` value without its path | what the ring fills with when no call of the pages held is the agent's |
   | `files` | the kept files before the page, each hash once, in the order handed over, the newest 500: the `content` of their `vymalo.artifact` activities | unioned with the files of the turns held: an `Image` of a surface may name only a file the thread holds |

   The web rebuilds its state from the carry of the **oldest page it holds** and the frames of the pages it holds, oldest first, then the stream; an older page
   puts its frames in front and replaces the carry. The invariant, tested on every golden and on generated logs (`orchestrator/crates/agui-projection/tests/carry.rs`,
   against a second implementation of `usage.ts` written for the test), and again with the web's own folds on the pages the orchestrator wrote
   (`examples/history/usage-turns.walk.json`, `file-turns.walk.json`): `summarize` of that state equals `summarize` of a fold of the whole thread, the files held and carried
   are the thread's, and `turns` plus the turns held is the thread's. **What a carry cannot do:** it is a summary and names no call, so a call that a page held says again
   after the carry counted it is counted twice by that reader (a replay counts it once); agents say a call once per task, and a test pins the limit (`tests/carry.rs`). The number of a turn is the one thing that is a *rule* and not a fold: it counts what the web draws
   (`drawsPart`), checked against the web on the goldens (`history-turns.dom.test.tsx`).

## Errors

| Status | When |
|---|---|
| 400 | `before`, `since` or `after` is not an integer of 1 or more, `limit` is outside `1..=maxTurns`, or parameters that exclude each other are given |
| 401 | no identity (owner and signed-in routes) |
| 403 | no role of the caller holds `thread.read`, or their roles grant nothing |
| 404 | the thread or the link does not work for the caller (one answer, one body) |
| 406 | `Accept` excludes `application/json` |
| 429 | public route: too many requests for the link or for all links (`Retry-After`), or the link's stream permits are taken (`code: too_many_streams`) |
| 503 | the store is unavailable (`Retry-After`) |

**The public route holds one of the link's stream permits for as long as it folds**, as an open connect does (5 per link, 50 in all by default): a
request there costs one limiter token and a full fold, and the permit is what bounds how many folds run at once. A 404 costs the shared bucket
more, as for every public route.

## Configuration

| Key | Default | Meaning |
|---|---|---|
| `ui.history.initialTurns` | 12 | turns the web asks for when it opens a thread (served by `GET /api/config`) |
| `ui.history.pageTurns` | 20 | turns of the first older page; later ones grow (20, 40, 80, up to `maxTurns`) |
| `ui.history.windowed` | `true` | whether the web opens a thread from its history; `false` opens it as it always did, by replaying the log |
| `ui.history.projection`, `ui.history.maxTurns` | the build's, `server.history.maxTurns` | not keys of `ui.history`: the `projection` version this server writes, and the largest page it accepts (where the web's growing pages stop), served beside the others; a client with stored frames compares the version before it paints from them |
| `server.history.maxTurns` | 100 | the largest `limit`, and the most a `since` read goes back |
| `server.history.maxPageBytes` | 4 MiB | see rule 4 |

`ui.history.initialTurns` and `pageTurns` may not exceed `server.history.maxTurns` (the file is refused at startup). Full table: [`config.md`](../config.md).

**A 404 of the history route is not "the thread is not there".** An orchestrator that does not serve the route answers it too.
So the web opens the thread by the replay, and the connect stream says whether the thread is there.
**The presence of `ui.history` in `GET /api/config` is the capability.** Only a process that mounts the AG-UI surface on a role that serves routes serves it (`orchestrator/bin/orchestrator/src/config/root.rs`, `Config::public_config`).
An orchestrator without the route, an older one, or a worker leaves it out. A client then falls back to the connect stream from the first event, as it did before.
**A reader with no session does not learn it.** `GET /api/config` is behind the identity layer.
So the web, opened on a public link with no sign-in, reads no configuration. It does not wait for one either. The signed-in client holds a refused request for a sign-in. So the web does not read it through that client.
It has the defaults at once, with no `ui.history`, and replays the log through the public connect route, as it did before.
`getPublicSharedThreadHistory` is served, limited and tested for a client that knows the route is there. The web will use it when the configuration has a public twin (not built).
The `ui.clientCache` key of [ADR 0060](../../architecture/09-architecture-decisions.md) is not built.

**What a read costs** is exposed at `/metrics`: `history_pages_total`, `history_events_folded_total` and `history_fold_seconds_total` (this process's, naming no thread and no person).
