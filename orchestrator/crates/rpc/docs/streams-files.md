# Streams and files

## Streams

`runAgent` and the three connects ask the handler for `application/cbor-seq` (ADR 0118, `agui/1`), decode its body incrementally (`orch_agui_proto::compact::Decoder`) and yield each item as it arrives. `[1, id, event]` is `AguiFrame{kind: event}`, `[2, seq]` is `{kind: cursor}`, `[6]` is `{kind: keepalive}`.

CrateStack answers a stream before its first item, so a handler refusal (404, 409, 422) is the stream's one item. An error with the code and message, at HTTP status 200.

## Files (ADR 0133)

- `exportThread`, `readArtifact`, `readSharedArtifact`, `readFile`, `readPublicSharedArtifact` answer a stream of `FileFrame`, read as it comes. The headers (`Content-Type`, `Content-Disposition`, `Cache-Control`, `ETag`, `Content-Length`) become the `head` item; then `data` items of at most 256 KiB (`forward::MAX_PIECE_BYTES`). A `3xx` with `Location` is one `redirect` item. A refusal is the first and only item.
- `uploadAttachment` and `uploadFile` take the argument `data` (`Bytes`) as the raw request body. `mediaType` becomes its `Content-Type` and `filename` the `filename` of its `Content-Disposition`. `Route::upload` and `Route::file` mark these procedures.
- The file never becomes a JSON value, which keeps a 10 MiB file out of a 10-million-member array. The `/rpc` body is at most `MAX_BODY_BYTES` (16 MiB), since a file is sent as CBOR.
