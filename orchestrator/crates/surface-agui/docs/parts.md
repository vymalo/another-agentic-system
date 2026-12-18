# The parts of a message (ADR 0128)

A run may carry `forwardedProps["vymalo.parts"]`. Data and the ids of files the person uploaded ([`message-parts-v1.md`](../../../../docs/api/message-parts-v1.md)). The surface parses it (`orch_app::parts`) and reads each file through `App::message_parts`. It gives the result to the run's first message: `Inbound.parts` for a new thread, `Input::UserMessage.parts` for an existing one.

- The setting is `Intake.parts` (`chat.parts`, on by default). While off, a run naming a part is `422 parts_unavailable`; one naming none is unaffected.
- Refused: a run that makes a fork, or whose message stops the run before it (they hold words only). A message to a thread whose job runs when the live card does not take its parts (`422`, nothing written).
- A retry of a message the log holds attaches and reads no part.
- The capabilities document lists `vymalo.inputModes` for an agent that lists `file-refs/v1`, and `vymalo.partLimits` once parts are on. Test: `tests/parts.rs`.

Questions: [answers](questions.md).
