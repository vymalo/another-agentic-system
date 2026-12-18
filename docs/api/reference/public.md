# Without sign-in

[Index](../reference.md).

Called at `/public/rpc/procedure.<name>`, with no identity.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `getPublicAuth` | query | Reads where a browser signs in: issuer, client id and scope. | none | `BrowserAuth` |
| `getPublicSharedThread` | query | Reads a thread shared with a public link. | `token`: `String` | `SharedThread` |
| `getPublicSharedThreadHistory` | query | Reads a page of the history of a thread shared with a public link. | `token`: `String`, `before?`: `Int`, `limit?`: `Int`, `since?`: `Int`, `after?`: `Int` | `HistoryPage` |
| `connectPublicSharedThread` | stream | Follows a thread shared with a public link and streams its frames. | `token`: `String`, `lastEventId?`: `Int`, `mode?`: `ConnectMode` | stream of `AguiFrame` |
| `readPublicSharedArtifact` | stream | Streams a file of a thread shared with a public link, or says `file_erased` when the age sweep removed it. | `token`: `String`, `sha256`: `String`, `download?`: `Boolean` | stream of `FileFrame` |
