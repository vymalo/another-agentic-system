# Every key: sharing

A thread can be shared by a revocable link ([ADR 0040](../../../architecture/09-architecture-decisions.md)). The section is the deployment's **cap** on what any thread may be shared as; **absent, nothing is shared** (`mode: disabled`). What is served is the narrower of a thread's own visibility and the cap, read when a link is opened. Lowering the cap narrows every link at once with no data change. Raising it brings them back. The file is read once at startup, so a change is a restart, which also ends every open stream. **Roll the build out everywhere before raising `mode` above `disabled`**: an older build cannot read a log that holds a `thread_shared` event (migration `0015`).

| Key | Type, default |
|---|---|
| `sharing.mode` | `disabled` \| `internal` \| `public`, `disabled`. `internal`: signed-in people who have the link; `public`: anybody who has it |
| `sharing.secret` | **secret**, ≥ 32 bytes, **never the same as `threadTools.secret`**; required unless `mode` is `disabled`. A link is `base64url(nonce ‖ HMAC-SHA256(secret, "share/v1" ‖ thread_id ‖ nonce)[0..16])`: a copy of the database alone cannot make one, and the owner can copy their link again (recomputed under the current secret). Losing it ends every link until owners copy them again |
