# Uploads: the artifact as built

Part of [4. The artifact](artifact.md).

- **The part is a `data` part.** The A2A library (`a2a-lf`) refuses a part with none of `text`, `raw`, `url`, `data`, so the agent sends `data: {}` (ignored) with `filename`, `mediaType` and `metadata[<URI>].uploadId`. A part naming no upload, or an id that is not 1 to 1024 bytes, is an ordinary `data` part.
- **Order of the checks.** Each failure is the same error, with the turn going on:
  1. the id is this deployment's and names this thread and job.
  2. its size is within `artifacts.upload.maxBytes` and the job has room (kept content costs nothing).
  3. the object exists, and its content is the key's hash (the store's checksum, else the object read once and hashed as it streams).
  4. its size is the declared one.
  5. it arrived before the URL expired (30 s skew). A store that cannot say when fails closed once the URL's life and skew pass.
  6. for an image type, its first 4096 bytes are that image.
- **The type is the one the object was put with**, the signed `content-type`. The sniff only validates an image type.
- An asked agent's artifact naming an upload, or one on a deployment with no `artifacts.upload` or no presigning store, is the same refusal.
