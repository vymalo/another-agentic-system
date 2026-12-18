# Mapping the port onto the engine

- **`send_stream`** calls `Engine::send` into the conversation (`context_id`, `None` for a thread's first message). The engine starts or continues a run, or answers the run that waits. The message carries its text, with a fork's history in front (ADR 0029). It also carries data parts and file ids (`SayPart`, ADR 0128), the picked model and the signer's statement. The client then follows `Engine::events` until the run ends or waits. A message sent again under its id reaches the run it started, so `find_task_by_message` answers `None`.
- **A steer** (`steer/v1`) is `Engine::steer` of the named task, with the message's data and files; the running task reads them at its next step. A run that has ended refuses it (`Rejected`) and the dispatcher sends the message after the turn.
- **`resubscribe`** follows a run that has not ended. **`get_task`** and **`cancel`** answer the run's state (an ended run is `NotCancelable`).

Envelopes and their keys: [envelopes](envelopes.md).
