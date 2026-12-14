# orch-sdk

The Rust client of the orchestrator's chat API. It is generated, not written. A CrateStack schema in [`orchestrator/schema`](../../schema) says what an operation takes and answers. `include_client_schema!` turns it into types and a typed client at compile time ([ADR 0125](../../../docs/architecture/09-architecture-decisions.md), proposed). There is no hand-written call in this crate. `publish = false`, like the rest of the workspace.

## Where it sits

A leaf. It depends on `cratestack-client` 0.23.1, the client half of CrateStack (the macro and the generated runtime, no server framework). It depends on no other crate of the workspace. Nothing in the workspace depends on it yet.

| Module | Schema | Holds |
|---|---|---|
| `orch_sdk::chat` | `schema/chat.cstack` | the 66 operations behind the identity layer |
| `orch_sdk::public` | `schema/public.cstack` | the 4 operations with no sign-in |

The schemas share types through `schema/shared/`, so a `SharedThread` or an `AguiFrame` has one shape in both modules.

## Build a client

```rust
use orch_sdk::{CborCodec, ClientConfig, CratestackClient, Url, chat};

let runtime = CratestackClient::new(
    ClientConfig::new(Url::parse("https://orchestrator.example.com")?),
    CborCodec,
);
let client = chat::client::Client::new(runtime);
let me = client.procedures().get_me(&chat::procedures::get_me::Args {}).await?;
```

Each module re-exports the generated items: `client::Client`, the types (`Thread`, `Me`, ...), and for each operation
`procedures::<name>::Args` and `procedures::<name>::Output`. `PROCEDURES` lists the operation ids; `SCHEMA_FILES` holds the
text of every file.

- **Signing in.** Attach a request authorizer to the `CratestackClient` before you build the client
  (`with_request_authorizer`). `public::client::Client` needs none.
- **Where.** The server ([`orch-rpc`](../rpc/README.md)) serves `chat` at `<origin>/rpc/...` and `public` at
  `<origin>/public/rpc/...`, so the base URL of a `public` client is `<origin>/public`.
- **Compact keys.** `Client::with_compact_keys(runtime)` instead of `Client::new(runtime)` turns on compact field keys
  (smaller payloads). The schemas carry no switch for it: it is a choice of the caller.
- **Another transport.** A host that sends through its own transport (the embedded app, a test) can do so once
  CrateStack's transport seam is released ([ADR 0025](../../../docs/architecture/09-architecture-decisions.md)). Until then the
  client sends over HTTP.

## The arguments of an operation

The convention is the same for every operation, so a forwarder can turn the arguments back into the REST call:

- a **path parameter** is an argument with its OpenAPI name (`threadId`, `token`, `agentId`);
- a **query parameter** is an optional argument with its OpenAPI name (`limit`, `cursor`, `before`);
- the **JSON body** is one argument, `body`;
- a **header** the operation reads is an optional argument. `promptUserSignature` is `Prompt-User-Signature`: the person's prompt envelope, a `COSE_Sign1` as base64url, of `runAgent`, `forkThread` and `startChildSession`. `lastEventId` is `Last-Event-ID`. `deviceId` is `X-Vymalo-Device`: the push device that shows the thread, of `connectThread` only.

The output is the 2xx body. An operation that answers no body (a 202 or a 204) answers `NoContent`, which is `{}`.

## The streams

`runAgent`, `connectThread`, `connectSharedThread` and `connectPublicSharedThread` return a stream of `AguiFrame`:
`{ kind, id?, seq?, event? }`. It mirrors the compact stream of ADR 0118. `kind: event` carries an AG-UI `event` and, for a resume point, its `id`. `kind: cursor` carries the `seq` where the log ends. `kind: keepalive` carries nothing. The
three list operations (`listAgents`, `listToolServers`, `listThreads`) also return a list, as the REST API does.

## What a schema cannot say

The generated types read and write the JSON of the REST API with these exceptions. A forwarder must know them.

- **A member that is absent is written as `null`.** The REST API refuses `null` in some bodies, so drop the `null` members
  before you send a body.
- **A list that may be absent is `Json`.** The schema language has no optional list: `String[]?` does not parse, and a
  required list fails to read when the member is missing. Such members (`aliases`, `tags`, `audience`, ...) are `Json?`.
- **A union is `Json`:** `handoffApproval`, `place`, and the AG-UI events and `RunAgentInput`.
- **`null` and absent are one.** `patchThread` cannot clear `model` or `reasoningEffort` with `null`, as the REST body can.
- **Timestamps are `String`**, RFC 3339 text, because `DateTime` writes the fraction differently from the REST API.
- **Names with a dot or a hyphen are `String`**, not an enum: `Permission.permission` and `TeamMember.history`.

## Tests

`cargo test -p orch-sdk`:

- `tests/schema.rs`: the procedures of both schemas are exactly the 48 operations of the list in the test. The four streams are the four AG-UI operations. The server's route tables (`orch_rpc::CHAT`, `orch_rpc::PUBLIC`) name exactly these procedures, and ask for the four streams as `application/cbor-seq`. A client (also with compact keys) is built against `http://localhost:1` without sending anything.
- `tests/wire.rs`: the examples of the chat API read into the generated types and write back unchanged, and the points above
  are pinned.
