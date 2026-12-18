# AG-UI binding: Connect binding (7 of 10)

[All parts](../connect-binding.md)

**How a request is served.** Nothing about a connection lives in the process. The replica reads the
thread's events from the first (`App::event_stream`: a log read, then wakeups, with a poll under
them) and folds all of them into the projector; the events up to the cursor are folded and not
written, which is what makes the preamble the same on every replica. So a client whose replica
dies reconnects to any other with its last `id:`, and a hundred viewers of one thread are a hundred
independent folds of the same log. Cost: a connect reads the thread's log from the start, even for
a cursor at its end. When the process shuts down and the stream has caught up, it ends without a
terminal event: a truncated stream, which the client resumes with its cursor. **Closing a connect
stream never cancels a run.**

> **History pages (2026-10-09, [ADR 0059](../../../architecture/09-architecture-decisions.md)):** a finite `history` read of this projection over settled chains, from the newest turn back (`getThreadHistory` and its two shared variants). Its pages tile a *replay* over a fixed thread meta, not every stream: a live stream's frames are rewritten by the live overlay. The `end` of a page is a settled `Last-Event-ID`: a connect from it says the rest. Contract and rules: [`history.md`](../../history.md).
