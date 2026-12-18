# Connect streams: cursor, titles, forks and capabilities

Part of [connect streams](connect-streams.md#connect-streams).

| File | Thread | What the viewer reads |
|---|---|---|
| `connect-cursor` | `gate hold`; the client held log event 2 and reconnects with `Last-Event-ID: 2` | The preamble (`RUN_STARTED` of the same run, `SUBAGENT_STARTED`, `STATE_SNAPSHOT`, none with an `id:`), then the rest of the run |
| `connect-title` | `echo hi`, finished, renamed `Fix the build` | The run, every snapshot saying the thread's current title, then the rename's own run: `RUN_STARTED`, `STATE_SNAPSHOT`, `RUN_FINISHED`, nothing between |
| `connect-description` | `echo hi`, finished, described by a person | The same for the description |
| `connect-fork` | `echo one`, `echo two`, the second edited into a fork (`{replace, text}`) | The fork: the parent's first run (events 1-5), the marker run, the edited message's run (job 2, `forkedFrom` in every snapshot) |
| `connect-fork-blocked` | `ask about branches` forked while it waits (`{after}`), then a run on the fork with the screen's messages (`msg-1`, the copy's) and `echo thanks` | The parent's run ending in its interrupt, the marker run, the new message's run: accepted, job 2. The question is not an interrupt of the fork |
| `connect-ci` | `verify-ci fix the login` under a CI gate, a red then a green report | One run across two attempts with a `vymalo.ci` card per report |

[The capabilities golden and its producer](connect-capabilities.md).
