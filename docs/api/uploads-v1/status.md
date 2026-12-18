# Uploads: status

Accepted as a design. The orchestrator's side is built and proven on mocks. The S3 adapter's cases ran against a local RustFS (not the whole chain, no live agent). Built: the tool, the extension on the card and in the message, the ingest of the reference, and presigned `PUT` and `HEAD`. For downloads: the presigned `GET` with the file routes' `302` ([downloads](downloads-a1.md#downloads-a1)). The chart's files host and `NetworkPolicy` are built, off by default.

**Not built:** the rollout, the web's upload surface (stopped by the owner: backend only), the orphan sweep (open question 46), and adam-rs's client side.
