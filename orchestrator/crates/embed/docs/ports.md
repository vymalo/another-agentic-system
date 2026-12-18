# Ports it chooses

| Port | Adapter |
|---|---|
| `ThreadStore` (with `UsageLedger`, `ThreadSearch`, `PromptStore`, `UserToolServerStore`, `PendingAuthorizations`) | `SqliteStore` |
| `Wakeup` | `SqliteWakeup`, in process |
| `AgentClient` | the caller's, generic |
| `AgentRegistry` | the static `AgentDirectory` the caller gives |
| `Clock`, `IdGen` | the system clock and UUIDv7 |
| `ChatModel` | the application's, via `EmbedPorts` (`Embedded::open_with`). None by default: a title is the message's first words and no description task runs |
| `Authenticator` | `RefuseAll`: the application states the person, no bearer is checked in process |
| `ArtifactStore` | the application's, via `EmbedPorts`; none by default |
| `PersonFiles` | the application's, via `EmbedPorts::files` (ADR 0128); none by default |
| `UserToolPorts` | the application's bundle via `EmbedPorts`; its `SecretStore` sits behind `orch-credential-broker`, which the application composes (this crate stays free of `axum`); off by default |

## What an embedder must change

Nothing, unless it names these types in full:

- A struct literal of `EmbedPorts` listing every field adds `files: NoPersonFiles` (`..EmbedPorts::default()` is unchanged).
- `Stack`, `Embedded` and `EmbedPorts` gain a last type parameter `F`, default `NoPersonFiles`; `Embedded::app()` returns `SharedApp<A, M, X, T, F>`.
- `post_message`, `post_message_with_id` and `create_thread` keep their signatures and send no parts.
- The crate depends on `bytes`, for `read_file`.
