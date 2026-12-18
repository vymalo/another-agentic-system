# A2A extension: child sessions (v1): 2. Activation, part 5

Part 5 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

A **deleted** session's `closed` event also carries `deleted: true` ([section 6](6-closing-a-session.md#6-closing-a-session)); every other event leaves it out. Events of one session come in the order above; events of different sessions interleave.

An event is a latency optimisation: a client that missed one (a stream that broke) learns the same from the task's sessions object
below, which every `Task` the agent returns carries.

### The sessions object

Every `Task` of the parent context that the agent returns to an activated request (the answer to `SendMessage`, the first event of
a stream, `GetTask`, each task of `ListTasks {contextId}`; a stream's later events are status updates and carry the events above)
carries under the URI in `Task.metadata` the sessions of the **parent context**, open first, then the 16 most recently
closed (a fixed 16):

Next: [part 6](2-activation-6.md).
