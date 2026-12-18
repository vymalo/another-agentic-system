# Signed requests to a tool server (v1): Time

This page is part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

## Time

| | |
|---|---|
| Lifetime | `exp - iat` is at most **60** seconds. A receiver refuses an object whose `exp - iat` is more than 60, or whose `exp` is before its `iat`: no honest orchestrator makes one |
| Clock skew | the two clocks are assumed to agree within **30 seconds** (NTP). A receiver accepts an object when `iat <= now + 30` and `now <= exp + 30` (all in whole seconds), and may use a smaller allowance |
| Where the time is read | the orchestrator reads its clock once per request, when it signs, so a request that waited in a queue before it is signed is not stale |
| A slow call | `exp` bounds *when the request must arrive*, not how long the tool may run. A call that takes minutes is signed once, at the start |

## Replay

A signature is not single-use by itself, and `cratestack_cose::open_claims` remembers nothing. **The receiving side records the
`cti`.** After every other check has passed, it records `(kid, cti)` with the expiry `exp + 30 s` and refuses the request if the
pair was already there: an *atomic insert-if-absent*, so two replicas that see the same header at once let exactly one through.
A recorded `cti` can be forgotten once `exp + 30 s` has passed, because the same header fails the time check from then on.

The `cti` is recorded **last, and only for an object that passed everything else**, so a flood of garbage fills nothing. With
at most 60 seconds of life and one `cti` per HTTP request, the store holds the requests of about a minute (a tool server that
sees 100 requests a second holds some six thousand sixteen-byte entries).

## What a tool server must check

In this order, each before the next. **Any failure of 1 to 6 is the same answer**: `401`, with nothing that says which check
failed (the server's log may say). 7 is `403`.

| # | Check | Detail |
|---|---|---|
| 1 | The header | present exactly once; at most 4096 characters; base64url without padding decodes; the request has no query string and no `Content-Encoding` |
| 2 | The object | `open_claims(resolver, bytes, "application/vnd.vymalo.tool-request.v1+cwt", b"")`: the strict parse, the `typ`, the `kid` found among the **pinned** keys, the Ed25519 signature. The pinned keys are Ed25519 only (`alg` -19) |
| 3 | The audience | `aud` equals the server's own audience string |
| 4 | The time | `iat`, `exp` and `cti` are all present; `exp - iat <= 60`; `iat <= now + skew`; `now <= exp + skew` |
| 5 | The request | the payload is the five members of [the payload](../signed-tool-requests-v1.md#the-payload-the-request-binding); `method` equals the request's method; `path` equals the request's path (against the path the server publishes, which is the path in the URL it gave the orchestrator, however a proxy in front of it rewrites); `body_sha256` equals the SHA-256 of the body bytes received |
| 6 | The `cti` | not seen before for this `kid`; recorded with the expiry `exp + skew` ([Replay](#replay)) |
| 7 | The owner | map `owner` to the server's own account for that person and apply **its own** policy to what the call asks. An owner the server does not know, or is not allowed to serve, is `403` |

`thread` is available to the tool after 7 (for audit, idempotency keys, tools scoped to a conversation). Remember that
**a key holder can name any owner**: the server must not give the orchestrator's key more reach than it would give the orchestrator.

### On cratestack

*Unverified against the server it is for* (vaam-apps' endpoint is not built); *verified 2026-11-02* for the library calls, which the
tests of `orch-signed-request` call. A cratestack 0.17 MCP endpoint does 2 with `StaticVerifierResolver` (one entry per pinned key) and
`open_claims`, in an `AuthProvider`; it declares the header with
`CredentialPresence::ask_provider()` and `Credential::header(headers, "tool-request-claims")` in `AuthProvider::credential`, so a
request without the header gets the 401 challenge before its body is read; and the guard then calls `authenticate` with
`RequestContext { method, path, query, body, .. }`, the canonical request: `body` is the exact bytes received, `path` is the
resource's path, `query` must be `None`. Steps 3 to 7 are the provider's. `with_credential_headers([HeaderName::from_static("tool-request-claims")])`
keeps the value out of the logs and out of rmcp.

## Keys and rotation

- The orchestrator holds **one Ed25519 private key per tool server entry**, in its configuration **by reference** (`{ env }` or
  `{ file }`, a PKCS#8 PEM; [`config.md`](../config/toolservers/every-key-continued.md#toolservers)), never in the file. A key is for **one** server: the
  server that pins its public half is the only one that can be told apart from another by it.
- The tool server pins **up to two** public keys at a time, so a key can change without a moment in which requests fail:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: keys and rotation
  [*] --> OneKey: the server pins K1, the orchestrator signs with K1
  OneKey --> BothPinned: the server also pins K2 (K1 still signs)
  BothPinned --> Switched: the orchestrator's configuration names K2 and the pods roll
  Switched --> OneKey2: the server unpins K1 once no pod signs with it
  OneKey2 --> [*]: the server pins K2, the orchestrator signs with K2
```

  The order matters and each step is safe where it stands: pin the new public key (an object signed with it is now accepted,
  and none exists yet), change the orchestrator (objects signed with the old key that are still in flight verify, because
  both are pinned), unpin the old one. A key is changed on a schedule and **at once** if it may have leaked.
- A `kid` is eight bytes, so two keys can share one in theory (about 2³² keys to find a collision). A receiver tries every pinned key
  whose `kid` matches; with two pinned keys that is a lookup, and `open_claims` does it.

## What the orchestrator does when it cannot sign

The relay sends **nothing** to a signed server it cannot sign for: the key does not parse, the owner or the path is longer than the
limits above, the clock is not readable, or the request has no thread (a signed server is called only for a thread, and the relay
always has one). The call fails as `Misconfigured` ("the server is not set up for use", [`thread-tools-v1.md`](../thread-tools-v1/attached-servers-and-the-relay-slice-8.md#errors-of-a-call)),
never as an unsigned request and never with a bearer. A server that answers 401 or 403 is `Unauthenticated` or `Forbidden`, as for any server;
the error and the steps hold no key, no header value and no claim.

## Worked example

A **throwaway** key, published here so that an implementation can check itself. **It is public: never pin it anywhere that matters,
and never sign anything with it outside a test.** The same values are in `orchestrator/crates/signed-request/tests/vectors/v1.json`,
and a test fails if this page and that file disagree.

| | |
|---|---|
| Private seed (32 bytes) | `7468726f77617761792d656432353531392d736565642d646f2d6e6f742d7573` (the ASCII text `throwaway-ed25519-seed-do-not-us`) |
| Public key | `0b9dad9357600169c616911b2894775ce6b806321242ecc7b55ead663ede4e63` |
| `kid` | `34b84aeaf4b08543` |
| Audience | `https://tools.example/mcp` |
| `iat`, `exp` | `1790000000`, `1790000030` |
| `cti` | `0102030405060708090a0b0c0d0e0f10` |

The request, a `tools/list` of the MCP endpoint at `https://tools.example/mcp`, for the thread `0194a6c2-6b1e-7c3a-9f40-5d2e8b7a1c33`,
owned by `amina@example.com`:

```text
POST /mcp HTTP/1.1
Host: tools.example
Content-Type: application/json
Tool-Request-Claims: <the value below>

{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}
```

The body is 58 bytes; `body_sha256` is `17b0e4fe8898d0f7b668dd1437d3078266e8d170bc490ebbb012e2bbbcd7b913`. The payload (188 bytes):

```json
{"method":"POST","path":"/mcp","body_sha256":"17b0e4fe8898d0f7b668dd1437d3078266e8d170bc490ebbb012e2bbbcd7b913","thread":"0194a6c2-6b1e-7c3a-9f40-5d2e8b7a1c33","owner":"amina@example.com"}
```

The `COSE_Sign1`, 379 bytes, taken apart:

```text
d2                                       tag 18 (COSE_Sign1)
84                                       array of 4
  58 76                                  protected: bstr of 118 bytes
    a4                                   map of 4
      01 32                              1 (alg): -19 (Ed25519)
      04 48 34b84aeaf4b08543             4 (kid): 8 bytes
      0f a4                              15 (CWT claims): map of 4
        03 78 19 68747470733a2f2f746f6f6c732e6578616d706c652f6d6370
                                         3 (aud): "https://tools.example/mcp"
        04 1a 6ab13b9e                   4 (exp): 1790000030
        06 1a 6ab13b80                   6 (iat): 1790000000
        07 50 0102030405060708090a0b0c0d0e0f10
                                         7 (cti): 16 bytes
      10 78 2a 6170706c69636174696f6e2f766e642e76796d616c6f2e746f6f6c2d726571756573742e76312b637774
                                         16 (typ): "application/vnd.vymalo.tool-request.v1+cwt"
  a0                                     unprotected: {}
  58 bc <the 188 payload bytes>          payload
  58 40 52cbf9697976fd425106240e9a43b84d6f0234abb2fc03ea0d482550f468b09c27f3e87381cf5ddde735f40f89c67d685b67682ee15efb99b74d3cc46ffc5b00
                                         signature: 64 bytes
```

The value of the header (the 379 bytes as base64url without padding, 506 characters, on one line):

```text
0oRYdqQBMgRINLhK6vSwhUMPpAN4GWh0dHBzOi8vdG9vbHMuZXhhbXBsZS9tY3AEGmqxO54GGmqxO4AHUAECAwQFBgcICQoLDA0ODxAQeCphcHBsaWNhdGlvbi92bmQudnltYWxvLnRvb2wtcmVxdWVzdC52MStjd3SgWLx7Im1ldGhvZCI6IlBPU1QiLCJwYXRoIjoiL21jcCIsImJvZHlfc2hhMjU2IjoiMTdiMGU0ZmU4ODk4ZDBmN2I2NjhkZDE0MzdkMzA3ODI2NmU4ZDE3MGJjNDkwZWJiYjAxMmUyYmJiY2Q3YjkxMyIsInRocmVhZCI6IjAxOTRhNmMyLTZiMWUtN2MzYS05ZjQwLTVkMmU4YjdhMWMzMyIsIm93bmVyIjoiYW1pbmFAZXhhbXBsZS5jb20ifVhAUsv5aXl2_UJRBiQOmkO4TW8CNKuy_APqDUglUPRosJwn8-hzgc9d3ec19A-Jxn1oW2doLuFe-5m3TTzEb_xbAA
```

To check a receiving side: pin the public key above, set the time to a second in `[1790000000 - 30, 1790000030 + 30]`, give the audience
`https://tools.example/mcp`, and the request above. Every check passes and the owner is `amina@example.com`. Each of these must fail, and
fails in the check named: `PUT` or `/mcp2` or one more space in the body (5); `aud` `https://other.example/mcp` (3); a time of
`1790000100` (4); the same header a second time (6); one changed character anywhere in the header (2, or 1 for a character outside the alphabet).

## Security notes

- **What it gives.** Authenticity of the orchestrator (a key only it holds), integrity of *this* request (method, path, body), the
  identity of the person and the conversation as the orchestrator asserts them, and a bounded replay window with single use
  when the server records the `cti`. It is not encryption: the transport is `https`, and a deployment sends a signed server's traffic
  over anything else only on a development stack.
- **What it does not give.** It does not make the owner's identity true: the orchestrator is the one that authenticated the person
  ([ADR 0033](../../architecture/09-architecture-decisions.md)) and the tool server trusts its key to say so. A key that
  leaks lets its holder name any owner on that server for as long as the key is pinned: scope one key to one server, keep it by
  reference in a secret store, rotate it, and let the server's own policy for the owner be as strict as it would be for the person.
- **No bearer, no shared secret.** There is nothing to copy out of the orchestrator's logs and replay after a minute, and nothing a tool
  server holds that lets it speak *as* the orchestrator to another server: it pins a public key.
- **Untrusted answers.** What the server answers is untrusted text, as before ([`thread-tools-v1.md`](../thread-tools-v1.md)).
- **Out of scope here.** The static bearer of A2A agents and the HMAC thread-tools token (an agent calling the orchestrator) are
  unchanged; so is who may reach which route of the orchestrator ([ADR 0080](../../architecture/09-architecture-decisions.md),
  "What is not decided here").

## How this page is kept true

| Where | What it proves |
|---|---|
| `orch-signed-request` (unit tests) | the bytes the orchestrator writes for the worked example are exactly the ones above; every field is bound (a different method, path, body, thread or owner fails); the limits above; a key that does not parse |
| `orch-tools-mcp` (`tests/signed.rs`) | a real MCP server over HTTP that speaks only `2026-07-28` and verifies every request as the table above says: the handshake, the listing and the call are each signed, with a fresh `cti`; no bearer is sent; the body digest is of the bytes on the wire; tampering fails; the legacy path is unchanged |
| `orch-signed-request` (`tests/cratestack.rs`, in the workspace's tests) | with `cratestack-cose` 0.17.2 used directly: the real `open_claims` opens what the orchestrator signs, with the contract's `typ`, an empty `external_aad` and the five members in order; the library's own Ed25519 signer writes the bytes of the vector; the reference verifier accepts what that signer signs and names another `typ` as the wrong one. **Until 2026-11-28 (ANR-1342)** these were a crate of its own, `orchestrator/crates/signed-request/interop`, with its own `Cargo.lock`, toolchain file and CI job `signed-request-interop`, and the orchestrator's writer was its own code |
