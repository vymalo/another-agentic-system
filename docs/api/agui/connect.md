# Connect stream

`GET /agui/threads/{threadId}/connect`: attach, replay, follow and resume. Our extension, a custom transport in the sense of the [transports page](https://docs.ag-ui.com/spec/1.0/basic/transports/index.md): it keeps the event model, patterns and processing rules, and frames JSON as the SSE binding does (diagrams: ADR 0012).

- [Request and refusals](connect/request.md)
- [Replay, tail, keepalive](connect/stream.md), [lifetime](connect/lifetime.md)
- [Resume points](connect/resume.md), [the head marker](connect/head-marker.md)
- [How a request is served](connect/serving.md)
- [Compact answers (`application/cbor-seq`)](connect/compact.md)
