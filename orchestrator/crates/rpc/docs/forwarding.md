# How a procedure runs

A forwarder turns its arguments back into the request that a handler of the HTTP edge serves. It sends the request to `internal` with `tower::ServiceExt::oneshot` on a task of its own. Turns the answer back into the output. The task starts the handler's stack at a worker's base, not on top of the generated dispatcher. That dispatcher's debug frame grows with each procedure of its module ([modules](modules.md)). It is aborted when the call is dropped.

One table per module (`CONVERSATION`, `COLLAB`, `AGENTS`, `IDENTITY`, `PUBLIC`, `src/registry.rs`; `CHAT` is the four together) is the whole mapping, a row per procedure. The handler's verb and path (`{placeholders}` are arguments of that name). It also says which optional arguments are query parameters and which are headers. The headers are `promptUserSignature` (`Prompt-User-Signature`), `lastEventId` (`Last-Event-ID`) and `deviceId` (`X-Vymalo-Device`, of `connectThread` only). Whether `body` is the JSON body. A `macro_rules!` writes the methods of `ProcedureRegistry` from it.

## The request

- Path values are escaped as one segment. The query holds the arguments that are not `null`.
- The body is `args.body` with every `null` object member dropped at any depth, sent as `application/json`. CrateStack writes an absent optional as `null`, and several REST bodies refuse it.

Next: [the caller](caller.md).
