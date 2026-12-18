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
