# A2A extension: uploads (v1): Downloads (A1), part 8

Part 8 of [A2A extension: uploads (v1): Downloads (A1)](downloads-a1.md).

The three downloads are the procedures `readArtifact`, `readSharedArtifact` and `readPublicSharedArtifact` ([ADR 0133](../../architecture/09-architecture-decisions.md)); `GET /api/threads/{threadId}/artifacts/{sha256}` and the two shared paths above name the handlers behind them. A `302` is no longer an HTTP answer to the caller. It is one `redirect` item of the stream, with `location` (the presigned URL) and `cacheControl`. A `500` or `503` is an error item: the first and only item of a stream refused before it opens. The page reads a redirect with `fetch` from the presigned URL. So the bucket must allow the page's origin (CORS), which a navigation never needed. The web reads these through its generated client (`lib/file-access.ts`) and shows the bytes from an object URL: no link can carry a file.

## Conformance

What a build is tested for (the orchestrator's fake agent plays the agent side; the adam-rs pull request tests the real one):

Next: [part 9](downloads-a1-9.md).
