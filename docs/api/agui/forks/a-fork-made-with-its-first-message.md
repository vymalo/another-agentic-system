# AG-UI binding: Forks (5 of 13)

[All parts](../forks.md)

### A fork made with its first message

*Built 2026-10-03, backend ([ADR 0042](../../../architecture/09-architecture-decisions.md), decisions 8 and 9); the web draft is a
later pull request.* "Fork from here" and "Continue with another agent" open a draft that writes nothing. The fork exists from
the first message, which is sent as a run that creates its thread: the consumer mints `threadId` as for any new thread and adds
`forwardedProps["vymalo.fork"] = {from, after}`. `messages` holds the one new message, and `agentId` is the agent that
answers, the parent's or another.

```mermaid
sequenceDiagram
  accTitle: Interaction: a fork made with its first message
  autonumber
  participant W as Screen (fork draft)
  participant R as Run route
  participant A as Application
  participant S as Store
  W->>R: POST /agui/agents/{agent}: threadId (minted), one message, vymalo.fork {from, after}
  R->>A: fork_and_send (thread.write on from, agent.invoke on the agent)
  A->>A: the cut, the message, its mentions and catalog checked
  A->>S: one transaction: the thread, events 1..=cut, thread_forked, the message, job_started, the delegation
  S-->>A: the fork, queued
  R-->>W: 200: RUN_STARTED of this run, the agent's events, RUN_FINISHED
  W->>R: the same request again after a lost response
  R-->>W: 200: attached to that run, nothing written
```
