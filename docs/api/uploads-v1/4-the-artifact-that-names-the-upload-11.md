# A2A extension: uploads (v1): 4. The artifact that names the upload, part 11

Part 11 of [A2A extension: uploads (v1): 4. The artifact that names the upload](4-the-artifact-that-names-the-upload.md).

A deployment that reaches the bucket another way (`artifacts.s3.publicEndpoint` of its own) must put the same limits there.
- Only the person's thread can name an upload: the MAC binds the thread and the job.
- Downloads are **not** part of this extension: the file routes stay the authorization point and redirect to a presigned `GET` (same ADR; [below](downloads-a1.md#downloads-a1)).
