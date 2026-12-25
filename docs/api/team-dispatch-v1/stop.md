# A stop of a team

Stop ends every turn that runs, then the thread. Stop and send does the same, and the held message starts the lead's next turn.

```mermaid
sequenceDiagram
    accTitle: How a stop ends the turns of a team
    actor P as Person
    participant S as The stop's row
    participant A as A member's agent
    participant W as The claim that reads the member
    participant L as Log
    P->>S: Stop
    loop until no turn runs
        S->>A: CancelTask, for each running task
        A-->>W: status canceled
        W->>L: agent_message {stopped: true}
        W->>L: turn_finished {outcome: stopped}
        S->>L: turn_finished, for a turn that was not sent
    end
    S->>L: thread_state cancelled
```

```mermaid
stateDiagram-v2
    accTitle: A member's turn while a stop is open
    [*] --> Waiting: turn_started
    Waiting --> Stopped: the stop, or its own claim
    Waiting --> Running: sent before the stop
    Running --> Stopped: the task is canceled
    Running --> Completed: the task ended first
    Stopped --> [*]
    Completed --> [*]
```

- While the stop is open, no member is sent anything. The fan-in of a stopped fan-out runs nobody.
- The end of a turn does not settle the thread while a stop is open. The stop writes `cancelled`.
- A stop looks again every second, ten times. If an agent still cannot be asked, the log says why and the job goes on.
- A stop while a hand-off waits ends the thread at once.

In code: `cancel_team` and `stop_member` in `app/src/dispatcher/team.rs`.
