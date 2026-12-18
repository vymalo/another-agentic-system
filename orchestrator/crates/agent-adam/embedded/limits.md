# Refusals, usage and limits

- **Parts the card does not take.** The client applies `orch_ports::parts_refusal` to its card, as the A2A adapter does. A file needs `with_input_modes` to list its type (which also lists `file-refs/v1`). Otherwise the message is `Unsupported` before the engine is asked, on a send and a steer. A data part is not judged: the engine carries it whatever the modes say.
- **Refused, never dropped:** a file by link (`attachments`), an access tier, a release, a UI action and a child session. So are a reasoning effort or a model the card does not list. A failed run's words (the engine's `error`) are never passed on. Engine errors map by class with fixed words. A shut-down engine is `Unreachable`.
- **`usage/v1`.** Each model call's report becomes a `Usage(Call)` envelope under `a2a:<run>:usage:<call>`, naming the model that served the call, its tokens and its window. So the log, the AG-UI `vymalo.usage` event and the accounting name the model a pick bound. A report the core refuses is `UsageRejected`. A billing id that is no label is dropped, as in the A2A mapping.
- **Not carried yet:** a task's usage totals, artifacts (files, A2UI surfaces), the resource report.

See also [live events and reasoning](live.md).
