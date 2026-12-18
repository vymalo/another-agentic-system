# A2A extension: child sessions (v1): 2. Activation

This page is part of [A2A extension: child sessions (v1)](../child-sessions-v1.md).

## 2. Activation

A client activates the extension by naming the URI in the `A2A-Extensions` header and, on a message, in `message.extensions`:

- on a message to the **parent context**, so that the parent's task reports its sessions ([section 3](2-activation-2.md#3-what-the-parent-task-says))
  and so that the person may be asked by a kept-open helper (adam-rs ADR 0045 decision 9: only a client that shows the sessions
  can answer for one);
- on `GetTask`, `SubscribeToTask` and `ListTasks {contextId}` of a **parent task**, so that the tasks it returns carry the sessions
  object;
- on **every request about a child context**: a message to it, and `GetTask`, `ListTasks`, `SubscribeToTask` and `CancelTask` of
  one of its rounds.

**Without activation**, the agent emits none of section 3 and puts none of it on a parent task, a helper is an ordinary step of the parent ([`steps-v1.md`](../steps-v1.md)),
and a request that names a child context or a round is refused with `InvalidParams` (`-32602`), before anything is written. Plain
`ListTasks` with no `contextId` lists root tasks only, activated or not.

Next: [3. What the parent task says](2-activation-2.md).
