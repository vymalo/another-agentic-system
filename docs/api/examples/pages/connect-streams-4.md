# Golden event transcripts: Connect streams, part 4

Part 4 of [Golden event transcripts: Connect streams](connect-streams.md).

| File | Thread | What the viewer reads |
|---|---|---|
| `connect-description.agui.json` | `echo hi`, finished, then described `Saying hi to the agent.` by a person | the replay of the run, every snapshot of it saying the description the thread has now, then the description's own run: `RUN_STARTED`, `STATE_SNAPSHOT`, `RUN_FINISHED` with nothing between |
| `connect-fork.agui.json` | `echo one`, `echo two`, the second message edited into a fork (`{replace, text}`) | the replay of the fork: the first run of the parent (events 1-5), the marker run, then the edited message's run (job 2, `forkedFrom` in every snapshot) |
| `connect-fork-blocked.agui.json` | `ask about branches`, forked while it waits (`{after}`), then a run **on the fork** with the messages the screen holds (`msg-1`, the copy's) and `echo thanks` | the parent's run ending in its interrupt, the marker run, then the run of the new message: accepted, job 2; the question is not an interrupt of the fork |

Next: [part 5](connect-streams-5.md).
