# A2A extension: uploads (v1): Downloads (A1), part 14

Part 14 of [A2A extension: uploads (v1): Downloads (A1)](downloads-a1.md).

- **No counters for downloads.** A redirect counts nowhere (how many `302`s, how many `HEAD`s or signings failed, how many files were streamed instead); the only trace of a failure is the problem log.
- **A second slot for the same hash overwrites the object's metadata** (its `content-type` and file name): the bytes are the same, the key is the same, and the later `PUT` wins. A fix is to short-circuit when `head(key)`
  finds an object already, or a signed `if-none-match: *` once that is verified on RustFS.
- **A transient store error in the ingest becomes a permanent refusal.** A `head`, `read_prefix` or `hash_object` that fails answers "the file could not be kept", and the idempotency key of the update keeps that answer on
  a redelivery, so the agent cannot try again. The refusal should be retried when the error is transient.
- **The upload id is signed with the thread-tools key itself**, with a domain line, not with a subkey derived from it (HKDF): a compromise of the one key is a compromise of both, and the domain line is the only
  separation.

Next: [part 15](downloads-a1-15.md).
