# A2A extension: uploads (v1): 4. The artifact that names the upload, part 4

Part 4 of [A2A extension: uploads (v1): 4. The artifact that names the upload](4-the-artifact-that-names-the-upload.md).

- **Deletion.** The bucket cannot hold an agent to the size it declared (`content-length` is among the headers a presigned `PUT` cannot sign). So the declared size, `artifacts.upload.maxBytes` and the job's limits are enforced **here, after the object is in the bucket**. An object whose reference is refused once the id has been read is therefore deleted, whatever the reason: its content is not the key's hash. Its size is not the declared one, it arrived late, an image that is not the image it says. The file is over `maxBytes` or the job's limits. Two things keep an object. A file of the thread already uses the key. Either this delegation has kept the content, or the thread's log holds an artifact with that hash. That artifact was put inline earlier or by an earlier slot, and its reference must go on working. A log of 2000 or more artifacts, which is not read whole, counts as holding it. A log that cannot be read. Keys are per thread, `threads/<thread>/<hash>`, so nothing outside the thread is touched. An id that opens nothing, an object that is not there and a store that fails while the object is read delete nothing.

Next: [part 5](4-the-artifact-that-names-the-upload-5.md).
