# A person's prompt library (v1): The variables: What the server logs

Part 16 of [A person's prompt library (v1): The variables](the-variables.md).

## What the server logs

A body, a title, an answer and a role value are **in no log line, trace or error text**: the request log holds the method and the path (which holds only
ids), a body that does not parse is answered in fixed words, and a problem names positions and ids and never quotes a value. A prompt is in no thread, no
fork and no export.
