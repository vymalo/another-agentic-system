# A2A extension: uploads (v1): 4. The artifact that names the upload, part 3

Part 3 of [A2A extension: uploads (v1): 4. The artifact that names the upload](4-the-artifact-that-names-the-upload.md).

- **Order of the checks**, each failure the same error and the turn going on: the id is this deployment's and names this thread and this job; its size is within `artifacts.upload.maxBytes` and the job has room
  (a content already kept costs nothing); the object exists; its content is the key's hash (the checksum the store gives, else the object read once and hashed as it streams, never held); its size is the
  declared one; it arrived before the URL stopped working (30 s of clock skew allowed; a store that does not say when the object arrived, or says it badly, cannot show that, so once the URL's life and the skew have passed it is refused: the check fails closed); for an image type, its first 4096 bytes are that image.

Next: [part 4](4-the-artifact-that-names-the-upload-4.md).
