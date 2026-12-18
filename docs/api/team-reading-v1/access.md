# Who may read what

The token is the grant: it names one thread, one agent and one job. The checks run in this order, and a call that fails one reads nothing.

1. The caller is the thread's addressed agent (`main`). An asked agent (`ask:<n>`) is offered nothing.
2. The thread is a team's, not over, and the token is for its current job.
3. The agent runs a member still on the team. A removed member reads nothing more.
4. `thread` is absent, or the thread itself, or **a child thread of it that belongs to the same person** (a helper session the team opened). Anything else gets one refusal, `that thread cannot be read from here`. That covers another person's thread, a sibling, a parent, a fork, a child of a child and a thread that is not there. A refusal never tells them apart.
5. For `steps`, the cursor is one this thread gave. A thread over 100,000 events is **not refused** ([long threads](steps.md#a-long-thread)).

The endpoint's guard accepts a `main` token only for the thread's addressed agent. A member that runs another agent cannot call the tool until the dispatcher slice mints tokens for members ([checkpoints](../team-checkpoints-v1/tool.md) have the same limit).

Every child thread of a team's thread is readable by that team. A preset cannot yet make a session private (slice T7).

**Not built:** the steps of a helper that is no child thread, and a dispatcher that gives members their own tokens.
