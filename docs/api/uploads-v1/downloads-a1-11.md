# A2A extension: uploads (v1): Downloads (A1), part 11

Part 11 of [A2A extension: uploads (v1): Downloads (A1)](downloads-a1.md).

- **A bucket quota or the orphan sweep (open question 46).** Until one exists, bytes the bucket takes stay until the ingest runs, and for good when the agent never names the `uploadId`: see *Security*. The sweep must cover keys of threads that no longer exist (ADR 0043) as
  well as keys of live threads that nothing refers to. **Required before uploads leave dev.**
- **A bound on the slots outstanding.** `request_upload` counts what the job has *kept*; a job can ask for any number of slots, each good for `artifacts.upload.ttlSecs`.

Next: [part 12](downloads-a1-12.md).
