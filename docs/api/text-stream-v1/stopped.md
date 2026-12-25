# Text stream: the words of a stopped reply

A person who stops an answer keeps what they read. The words are in the log, so they are there after a reload and on every device.

```mermaid
sequenceDiagram
    accTitle: How the words of a stopped reply reach the log
    actor P as Person
    participant S as The stop (any process)
    participant A as Agent
    participant W as The worker that reads the stream
    participant L as Log
    A->>W: chunks of the reply (kept in memory)
    P->>S: Stop, or Stop and send
    S->>A: CancelTask
    A-->>W: status canceled
    W->>L: agent_message {text so far, stopped: true}
    W->>L: agent_status canceled
    S->>S: waits at most 1 s for that end
    S--xL: writes the end itself only if the worker did not
```

```mermaid
stateDiagram-v2
    accTitle: What becomes of the words kept of a reply
    [*] --> Kept: first chunk, at offset 0
    Kept --> Kept: next chunk
    Kept --> Whole: the agent states the text
    Kept --> Stopped: status canceled
    Kept --> Lost: the worker dies
    Kept --> Dropped: a safety check stops the run
    Whole --> [*]
    Stopped --> [*]
    Lost --> [*]
    Dropped --> [*]
```

- The message has the stream's id, `final: true` and `stopped: true`. `stopped` is absent on every other message. No whole text follows.
- It comes before `agent_status canceled`, in the job it belongs to, after Stop and send too.
- It is no answer: it has no `purpose`, or `working` when the turn had announced its answer.
- The words are the reply's beginning. After a lost piece nothing more is kept, and a reply joined midway is not kept.
- A reply the agent gave up is kept only until its next one begins.
- Not kept: reasoning, and a run that a safety check stopped.
- A team member's words are kept the same way, before its `turn_finished` ([a stop of a team](../team-dispatch-v1/stop.md)).

On the wire: [frames of agent messages](../agui/outbound/frames-agent-messages.md). In code: `app/src/dispatcher/kept.rs`, `log_stopped_words` and `leave_the_end_to_its_reader` in `app/src/dispatcher.rs`, `AgentUpdate::Stopped` in `core/src/transition.rs`.
