# Uploads: deletion of refused objects

Part of [4. The artifact](artifact.md).

The bucket cannot hold an agent to its declared size (`content-length` cannot be signed in a presigned `PUT`). So the declared size, `artifacts.upload.maxBytes` and the job's limits are enforced after the object is in the bucket. Once the id has been read, an object whose reference is refused is deleted, whatever the reason. Wrong hash, wrong size, late arrival, an image that is not the image it says, or over `maxBytes` or the job's limits.

An object is kept in two cases:

- A file of the thread already uses the key. Either this delegation kept the content, or the log holds an artifact with that hash (inline earlier, or by an earlier slot). That reference must keep working. A log of 2000 or more artifacts is not read whole and counts as holding it.
- The log cannot be read.

Keys are per thread (`threads/<thread>/<hash>`), so nothing outside the thread is touched. An id that opens nothing, a missing object and a store failing during the read delete nothing.

The first build kept every object whose content was the key's hash; that left the bytes of a lied size outside every limit.
