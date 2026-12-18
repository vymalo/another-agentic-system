# How a procedure runs

A forwarder turns its arguments back into the request a handler of the HTTP edge serves, sends it to `internal` with `tower::ServiceExt::oneshot` on a task of its own, and turns the answer back into the output. The task starts the handler's stack at a worker's base, not on top of the generated dispatcher, whose debug frame is about 600 KiB and grows with each procedure. It is aborted when the call is dropped.

One table per schema (`CHAT`, `PUBLIC`, `src/registry.rs`) is the whole mapping, a row per procedure: the handler's verb and path (`{placeholders}` are arguments of that name), which optional arguments are query parameters, which are headers (`promptUserSignature` is `Prompt-User-Signature`, `lastEventId` is `Last-Event-ID`, `deviceId` is `X-Vymalo-Device` of `connectThread` only), and whether `body` is the JSON body. A `macro_rules!` writes the 88 methods of `ProcedureRegistry` from it.

## The request

- Path values are escaped as one segment. The query holds the arguments that are not `null`.
- The body is `args.body` with every `null` object member dropped at any depth (CrateStack writes an absent optional as `null`; several REST bodies refuse it), sent as `application/json`.

Next: [the caller](caller.md).
