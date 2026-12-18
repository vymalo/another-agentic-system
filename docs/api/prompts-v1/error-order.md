# Prompts: which error wins

Part of [errors](errors.md).

For every route: 401, 403 `no_access`, 415, then the request's shape (400 `bad_request`, `bad_scope`, `bad_cursor`, a path id of the wrong form). Then:

- `createPrompt`: 403 `forbidden`; then the values in the order `name`, `title`, `description`, `body` (size, characters), reference grammar, variables (each in order), `undeclared_variable`, `unused_variable`, `audience`. Then, in the store, 409 `name_taken`, `too_many_prompts`.
- `updatePrompt`: 404; 403 `forbidden` (judged on the resulting audience); 409 `stale_revision`; the values of the whole prompt as it would be, same order; 409 `name_taken`. A request that changes nothing writes nothing and keeps the revision, which is still checked.
- `deletePrompt`: 404, 409 `stale_revision`.
- `renderPrompt`: body shape (400), 404, 409 `stale_revision`, 422.

A write is one statement, so no prompt is half saved. A revision is a decimal string that grows with every write across all prompts and is never given twice.

**What the server logs.** A body, title, answer and role value are in no log line, trace or error text. The request log holds the method and the path (ids only), an unparsable body gets fixed words, and a problem names positions and ids, never a value. A prompt is in no thread, fork or export.
