# Child sessions: 2. Activation

Part of [child sessions (v1)](../child-sessions-v1.md).

A client activates the extension by naming the URI in the `A2A-Extensions` header and, on a message, in `message.extensions`:

- on a message to the **parent context**, so the parent task reports its sessions. A kept-open helper may then ask the person: only a client that shows sessions can answer for one (adam-rs ADR 0045 decision 9).
- on `GetTask`, `SubscribeToTask` and `ListTasks {contextId}` of a parent task, so its tasks carry the sessions object.
- on every request about a child context: a message to it, and `GetTask`, `ListTasks`, `SubscribeToTask` and `CancelTask` of one of its rounds.

**Without activation**, the agent emits and attaches none of [events](events.md) or the [sessions object](sessions-object.md). A helper is an ordinary step of the parent ([`steps-v1.md`](../steps-v1.md)). A request naming a child context or a round is refused with `InvalidParams` (`-32602`) before anything is written. Plain `ListTasks` with no `contextId` lists root tasks only, activated or not.
