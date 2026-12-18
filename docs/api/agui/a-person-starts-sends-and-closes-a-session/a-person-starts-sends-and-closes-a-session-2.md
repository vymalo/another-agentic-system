# AG-UI binding: A person starts, sends and closes a session (2 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a person starts, sends and closes a session
  [*] --> starting: child_session_start_asked
  starting --> opened: child_session_start_ended opened
  starting --> failed: child_session_start_ended failed
  opened --> [*]
  failed --> [*]
```

- **`vymalo.sessionStart`** (the parent's stream, `messageId: session-start-<request>`, said again with `replace: true`):
  `{request, agent, description, keepOpen, state, threadId?, session?, reason?, at}`. `state` is `starting`, `opened` or `failed`;
  `threadId` and `session` come with `opened`, `reason` with `failed`. `agent` and `description` are the person's words, `reason` is
  the agent's and **untrusted**: drawn as text. It holds no prompt: that is the child thread's first message.

- **`vymalo.session`, in the parent**, as in [Child sessions as subagents](../asked-agents-as-subagents/child-sessions-as-subagents.md#child-sessions-as-subagents), gains `by: "person"` when a
  person started the session (absent for the agent's own, so the frames of a log that never had a person's start do not move). A
  session a person started is a `SUBAGENT_STARTED` like any other.
