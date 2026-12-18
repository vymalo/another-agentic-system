# Examples and CI

```sh
cd orchestrator
cargo run -p orch-embed --example run_thread --locked
cargo run -p orch-embed --example kill_resume --locked
```

**`run_thread`** runs one thread on the in-process scripted agent (`orch-ports`'s `testkit`) and asserts the AG-UI events: one `RUN_STARTED`, one assistant `TEXT_MESSAGE_START`, the reply as `TEXT_MESSAGE_CONTENT` deltas, one `TEXT_MESSAGE_END`, one successful `RUN_FINISHED`, no `RUN_ERROR`.

**`kill_resume`** is the durability proof (ADR 0076, E4b). It runs in three processes.

1. The first opens the orchestrator on `orch.sqlite`, adam's engine on `agent.sqlite` and `EngineAgentClient`, with a scripted model and a host tool `step` (300 ms). It creates a thread whose run calls `step` five times.
2. The parent SIGKILLs it once the log holds the second step.
3. The second process opens the same files and waits for `Done`. The log must hold the run's answer, with its steps in order, once each, the first two among them.

The engine resumes at once and the run usually ends before the dispatcher re-attaches, so the dispatcher reads the ended run's answer; steps taken meanwhile were live events nobody followed, so the log lacks them. The run takes about 30 s (the dispatcher's job lease). `KILL_RESUME_DISABLED=1` shuts the second engine down at once, so the example fails.

See also: [CI](ci.md).
