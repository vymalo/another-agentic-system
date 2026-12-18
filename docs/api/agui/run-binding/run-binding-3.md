# AG-UI binding: Run binding (3 of 8)

[All parts](../run-binding.md)

`Accept` must say nothing, or admit `text/event-stream` or `application/cbor-seq` ([Compact
answers](../connect-binding/compact-answers.md#compact-answers)). `runId` and the message ids go in the log and must be at most 256
bytes. The route drops members the schema does not declare and logs a warning. A member of the wrong
type is a 400.

**A CBOR request.** The edge unwraps a signed stream and forwards its data with the content type the
stream names. For a client of ours that is `application/cbor`, with no `Content-Length`. The route
reads that body up to the same 8 MiB. The resource API converts it to the JSON value the route
reads ([ADR 0102](../../../architecture/09-architecture-decisions.md)), so the same
run in either encoding is the same run. The rest of the API reads 1 MiB.

**Refusals before the stream.** Each is an RFC 9457 `application/problem+json` response; nothing
was streamed and nothing was written.
