# The orchestrator's configuration file: sharing (1 of 14)

[All parts](../sharing.md)

## Every key (continued)

### `sharing`

A thread can be shared by a revocable link ([ADR 0040](../../../architecture/09-architecture-decisions.md)). The section is the
deployment's **cap** on what any thread may be shared as; **absent, nothing is shared** (`mode: disabled`), so a file with no
`sharing` behaves as before. What is served is the narrower of a thread's own visibility and the cap, read when a link is opened:
lowering the cap narrows every link at once with no data change, and raising it again brings them back. The file is read once at
startup, so a change of the cap is a restart, which also ends every open stream. **Roll the build out everywhere before raising
`mode` above `disabled`:** an older build cannot read a log that holds a `thread_shared` event (migration `0015`).

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `sharing.mode` | `disabled` \| `internal` \| `public`, `disabled`. `internal`: signed-in people who have the link; `public`: anybody who has it, signed in or not | — | now (S-B2, ADR 0040) |
