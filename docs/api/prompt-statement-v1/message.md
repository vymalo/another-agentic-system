# Prompt statement (v1): the message

Part of [A2A extension: prompt statement (v1)](../prompt-statement-v1.md).

![A signed prompt, from the person to the gateway](flow.svg)

```json
{"metadata": {"https://agents.vymalo.com/a2a/extensions/prompt-statement/v1": {
  "user": "<the person's envelope, base64url, byte for byte>",
  "binding": "<base64url of the CBOR preimage of p>"}}}
```

- **`user`** is the `COSE_Sign1` envelope exactly as the app sent it in `Prompt-User-Signature`.
- **`binding`** is the CBOR array `[agent, content_sha256, msg, props_sha256, thread]` whose SHA-256 is the envelope's `p`. `agent`, `msg` and `thread` are text. The two hashes are 32-byte strings, each the SHA-256 of the RFC 8785 form of the run request's JSON **as it arrived**. The orchestrator recomputes it at intake and keeps it with the envelope.
- **Both members or no entry.** The agent refuses an entry lacking either.
- The entry is omitted when the message carries no envelope.

Every route that writes a person's words computes the binding, forks and edits included, whether or not the client is in `auth.signingClients`. When it cannot be computed, or `p` is not the request's, a listed client is refused and another client's envelope is dropped. A binding over 1 KiB is `400`.

A send the orchestrator starts itself (an ask, a verification) carries **the envelope and binding of the thread's latest message**. Its model calls are the person's. If that message had none, none is sent. The gateway then refuses the call.

Each message brings its own entry. The envelope and binding live in the job ledger and the outbox row, never in the event log.

## In a chat of a shared project

The owner of a [shared project](../shared-projects-v1.md) has the work of its people counted for them. Every message of its chats has a third member:

```json
{"metadata": {"https://agents.vymalo.com/a2a/extensions/prompt-statement/v1": {
  "user": "<the writer's envelope>",
  "binding": "<the preimage of p>",
  "pledge": "<the owner's statement, base64url, byte for byte>"}}}
```

```mermaid
sequenceDiagram
    accTitle: The owner's statement, from the project to the gateway
    participant P as Person
    participant O as Orchestrator
    participant A as Agent
    participant G as Model gateway
    P->>O: a message, signed by its writer
    O->>O: read the project's statement of today
    O->>A: read the live card
    alt the card says pledge: true
        O->>A: user, binding and pledge
        A->>G: the model call with all three
        G-->>A: counted for the owner
    else it does not, or the project has no statement
        O--xA: nothing is sent, the job fails with the reason
    end
```

```mermaid
stateDiagram-v2
    accTitle: A message of a project's chat, and whether it is sent
    [*] --> ready: its turn has come
    ready --> sent: a statement, and a card that takes it
    ready --> refused: no statement, or a card that does not take it
    ready --> ready: the card or the project cannot be read, tried again
    sent --> [*]
    refused --> [*]
```

- **`pledge`** is the `statement` of [`putProjectPledge`](../shared-projects-v1/pledge.md#the-statement) as the owner sent it. The orchestrator reads it from the project for each message. No outbox row or event holds it.
- **It goes on both wires.** On the compact wire the whole entry is sent for such a message, beside the input's `envelope`.
- **The agent sends it with every model call** of that message, in the header `Project-Pledge`. The orchestrator does the same with its own calls and the relay's.
- **An agent never leaves it out.** A call without it would count for the writer.
