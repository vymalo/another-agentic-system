# orch-sdk

The Rust client of the orchestrator's chat API, generated, not written. A CrateStack schema in [`orchestrator/schema`](../../schema) says what an operation takes and answers. `include_client_schema!` turns it into types and a typed client at compile time ([ADR 0125](../../../docs/architecture/09-architecture-decisions.md), proposed). No call is hand-written. `publish = false`.

A leaf. `cratestack-client` 0.23.1 (the client half of CrateStack, no server framework) is its only dependency in the workspace's graph, and nothing depends on it yet.

| Module | Schema | Holds |
|---|---|---|
| `orch_sdk::chat` | `schema/chat.cstack` | the 66 operations behind the identity layer |
| `orch_sdk::public` | `schema/public.cstack` | the 4 operations with no sign-in |

The schemas share types through `schema/shared/`, so a `SharedThread` or an `AguiFrame` has one shape in both modules.

```rust
use orch_sdk::{CborCodec, ClientConfig, CratestackClient, Url, chat};

let runtime = CratestackClient::new(
    ClientConfig::new(Url::parse("https://orchestrator.example.com")?),
    CborCodec,
);
let client = chat::client::Client::new(runtime);
let me = client.procedures().get_me(&chat::procedures::get_me::Args {}).await?;
```

Each module re-exports `client::Client`, the types (`Thread`, `Me`, ...) and per operation `procedures::<name>::Args` and `Output`. `PROCEDURES` lists operation ids; `SCHEMA_FILES` the schema text.

- [Client options](docs/client.md)
- [Arguments and streams](docs/arguments.md)
- [What a schema cannot say](docs/limits.md)
- [Tests](docs/tests.md)
