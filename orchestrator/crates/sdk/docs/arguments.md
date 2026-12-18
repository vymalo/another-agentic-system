# The arguments of an operation

The convention is the same for every operation, so a forwarder can turn the arguments back into the REST call:

- a **path parameter** is an argument with its OpenAPI name (`threadId`, `token`, `agentId`);
- a **query parameter** is an optional argument with its OpenAPI name (`limit`, `cursor`, `before`);
- the **JSON body** is one argument, `body`;
- a **header** the operation reads is an optional argument: `promptUserSignature` is `Prompt-User-Signature` (the prompt envelope, a `COSE_Sign1` as base64url, of `runAgent`, `forkThread`, `startChildSession`); `lastEventId` is `Last-Event-ID`; `deviceId` is `X-Vymalo-Device` (the push device that shows the thread; `connectThread` only).

The output is the 2xx body. An operation that answers no body (202, 204) answers `NoContent`, which is `{}`.

## The streams

`runAgent`, `connectThread`, `connectSharedThread` and `connectPublicSharedThread` return a stream of `AguiFrame` `{ kind, id?, seq?, event? }`, mirroring the compact stream of ADR 0118:

- `kind: event` carries an AG-UI `event` and, for a resume point, its `id`;
- `kind: cursor` carries the `seq` where the log ends;
- `kind: keepalive` carries nothing.

`listAgents`, `listToolServers` and `listThreads` also return a list, as the REST API does.
