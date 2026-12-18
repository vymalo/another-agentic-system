# How the server build's client behaves

- **Endpoints.** Serves `AgentTransport::Local` only. An A2A endpoint is `Unsupported`; a local endpoint of a kind this process does not host is `Unreachable` (transient: another process may host it).
- **Caller and tasks.** The caller is `orch:<agent id>`, so two agents of one kind never see each other's tasks. A task id is `task_id_for(kind, caller, context, message id)`: the same message twice reaches one task, and `find_task_by_message` answers `Some` only if it exists. `SendRequest.context_id` is `None` for a conversation's first message: the runtime starts one and the task names it ([ADR 0055](../../../../docs/architecture/09-architecture-decisions.md));
- **`send_stream`** submits, then subscribes. A request that names a task sends a follow-up to an `input-required` task; `referenceTaskIds` are the request's ([ADR 0021](../../../../docs/architecture/09-architecture-decisions.md)). The first frame is a snapshot. The stream ends after the event that finishes the task or leaves it waiting, and after the first error. A stream that closes without an event is a `Protocol` error.
- **`resubscribe`** works while the task is unfinished, from any process; a finished or unknown task is `TaskNotFound`. `cancel` reads back `canceled`; a finished task is `NotCancelable`.
- **Errors.** `TaskNotFound`, `NotCancelable`, `InvalidParams` (as `Rejected`) keep their meaning. An unavailable runtime is `Unreachable`, anything else `Protocol`.
- **`read_card`** needs no runtime: description, crate version, no releases, UI or tier.
