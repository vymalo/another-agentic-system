# How a connect request is served

Nothing about a connection lives in the process. The replica reads the thread's events from the first and folds all of them into the projector. The read is `App::event_stream`: a log read, then wakeups, with a poll under them. Events up to the cursor are folded and not written, which makes the preamble the same on every replica.

So a client whose replica dies reconnects to any other with its last `id:`. A hundred viewers of one thread are a hundred independent folds of the same log. The cost: a connect reads the thread's log from the start, even for a cursor at its end.

When the process shuts down and the stream has caught up, it ends without a terminal event. The stream is truncated, and the client resumes with its cursor. **Closing a connect stream never cancels a run.**

![Replica A dies; the client resumes on replica B](connect-sequence.svg)

**History pages** (ADR 0059): a finite `history` read of this projection over settled chains, from the newest turn back (`getThreadHistory` and its two shared variants). Its pages tile a *replay* over a fixed thread meta, not every stream: a live stream's frames are rewritten by the live overlay. The `end` of a page is a settled `Last-Event-ID`: a connect from it says the rest. Rules: [`history.md`](../../history.md).
