# Every key: provisioner

A person's own agents on the platform (the `AgentProvisioner` port). **Absent is off**; `--print-config` prints nothing of it. A build without the Cargo feature `provisioner-platform` refuses the section (exit 78).

**On the message path** (ANR-806). A person's message to the agent the deployment calls `coder` first asks the platform for **the person's own agent**. The agent is called `coder` by id or alias, and its kind is listed in `kinds`. It is named `<kind>-<owner>`, where `<owner>` is 24 hex digits of the SHA-256 of the user id. It is made when there is none, resumed when suspended, and waited for until `ready`. Only then is the message written and **sent to that agent** (the registry lists it under `<kind>-<owner>`; the thread's target stays the configured agent). Two messages at once make one agent. The shared `chat` agent and any other never go through it.

| Outcome | Answer |
|---|---|
| not ready at `readyTimeoutSecs` | **503** `agent_not_ready` ("your coder agent is not ready after 120s") with `Retry-After`; **nothing is written**; the agent keeps getting ready |
| platform down | 503 "your coder agent could not be made ready" |
| platform refuses the orchestrator's token or the form | 500 (the deployment's fault), logged with the cause |
| platform reports `Blocked` | waited for (a fresh database or a referent not made yet passes) |
| a reason waiting cannot clear (`NameConflict`, `CNPGNotInstalled`) | 500 `agent_blocked` ("your coder agent is blocked: NameConflict") |
