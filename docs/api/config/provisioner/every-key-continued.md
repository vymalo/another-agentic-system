# The orchestrator's configuration file: provisioner (1 of 7)

[All parts](../provisioner.md)

## Every key (continued)

### `provisioner`

A person's own agents on the platform (the `AgentProvisioner` port). **Absent is off**: nothing changes, and
`--print-config` prints nothing of it.

**On the message path** (ANR-806). With the section, a person's message to the agent the deployment calls `coder` first asks the platform for **the person's own agent** of that kind. The agent is called `coder` by its id or one of its aliases, and its kind is listed in `kinds`. Its name is `<kind>-<owner>`, where `<owner>` is 24 hex digits of the SHA-256 of the person's user id. The agent is made when there is none (a first message), resumed when it is suspended, and waited for until it is `ready`. Only then is the message written and **sent to that agent** (the registry lists it under `<kind>-<owner>`; the thread's target stays the configured agent). Two messages at once make one agent. The wait ends at `readyTimeoutSecs`. Then the person gets a **503** `code: agent_not_ready`, "your coder agent is not ready after 120s", with `Retry-After`, and **nothing is written**. They send the message again, and the agent keeps getting ready meanwhile. A platform that is down is a 503 "your coder agent could not be made ready". One that refuses the orchestrator's token or the form is a 500 (the deployment's fault, never the person's), logged with the cause;
