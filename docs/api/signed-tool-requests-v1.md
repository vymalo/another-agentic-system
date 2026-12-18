# Signed requests to a tool server (v1)

- **Status:** **proposed (2026-11-02)**, written before the code and implemented by the same change
  ([ADR 0080](../architecture/09-architecture-decisions.md)). The orchestrator's side is built
  (`orch-signed-request`, `orch-tools-mcp`, the relay and `toolServers[].signing`), proven on mocks and, when it was written, against
  the real `cratestack-cose` 0.17.2 (the [interoperability crate](signed-tool-requests-v1/time.md#how-this-page-is-kept-true), run on 2026-11-02, locally and by its CI job on
  the pull request that brought it, #311). **No tool server verifies it yet**: the receiving side of the first one (vaam-apps, on a cratestack 0.17.2
  MCP endpoint) is written against this page.
  **Amended 2026-11-28 (ANR-1342):** `orch-signed-request` wrote the claim object with a writer of its own until now; it now calls the
  real `cratestack_cose::sign_claims`, and its reference verifier the real `open_claims`, and the interoperability crate is part of
  that crate's own tests. The format, the [worked example](signed-tool-requests-v1/time.md#worked-example) and what a tool server accepts **do not change**.
- **Served by:** nobody: this is not an A2A extension and an agent never sees it. **Used by:** the orchestrator's relay when it
  calls a tool server on an agent's behalf, and the tool servers that choose to verify it.
- **Decided in:** [ADR 0080](../architecture/09-architecture-decisions.md); it extends the relay of
  [ADR 0024](../architecture/09-architecture-decisions.md) and replaces, for a server that is configured for it, the
  static bearer of [`config.md`](config/toolservers/every-key-continued.md#toolservers).
- **Not in this page:** the token the orchestrator gives an *agent* to call the orchestrator
  ([`thread-tools-v1.md`](thread-tools-v1/trying-it.md#the-token)), and the MCP revision the connection speaks
  ([`config.md`](config/toolservers/every-key-continued.md#toolservers), `toolServers[].protocol`).

Facts about third parties are marked *verified* (with a date and a source) or *unverified*; see
[Verified and unverified](signed-tool-requests-v1/verified-and-unverified-2026-11-02.md#verified-and-unverified-2026-11-02).

## Purpose

A tool server that does something *for a person* (reads their orders, places something in their basket) has to know
**which person**, and has to be able to trust the answer. Until now the relay sent the server one static bearer token and
some static headers, the same for every thread and every person: the server could learn who *the orchestrator* was and nothing
else. This page defines what the relay sends instead, to a server that is configured for it:

- **one header on every HTTP request**, holding a short-lived object signed with a key only the orchestrator has;
- the object says **which request it is for** (method, path, a digest of the exact body bytes), **for whom** (the thread's owner)
  and **in which conversation** (the thread);
- the server pins the orchestrator's public key, checks the object, and then authorises *the owner* as it would any person.

A signed server is sent **no bearer**. A server that is not configured for signing is sent what it was sent before.

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: signed requests to a tool server (v1)
  accDescr: A sequence diagram, between Agent, Relay (orchestrator), Signing key (configuration, by reference), Tool server (pins the public key).
  autonumber
  participant A as Agent
  participant R as Relay (orchestrator)
  participant K as Signing key (configuration, by reference)
  participant S as Tool server (pins the public key)

  A->>R: tools/call vaam__list_orders (the thread-tools token, thread T)
  R->>R: the thread's owner O (the identity the orchestrator holds for T)
  R->>R: the HTTP request: method, path, body bytes B
  R->>K: sign {aud, iat, exp, cti} + {method, path, sha256(B), T, O}
  K-->>R: COSE_Sign1 (Ed25519)
  R->>S: POST /mcp, Tool-Request-Claims: base64url(COSE_Sign1), body B (no Authorization)
  S->>S: 1 header, 2 signature and pinned key, 3 aud, 4 iat and exp, 5 method, path, body digest
  S->>S: 6 cti not seen before (recorded), 7 authorise O
  alt every check passes
    S-->>R: the MCP answer
  else a check fails
    S-->>R: 401 with no detail (403 when O is authentic but not allowed)
  end
  R-->>A: the tool's result, or an error that holds no credential
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: signed requests to a tool server (v1)
  [*] --> Minted: the relay signs, just before the bytes are sent
  Minted --> Sent: the request leaves with the header
  Minted --> [*]: signing fails (nothing is sent)
  Sent --> Accepted: every check passes, cti recorded
  Sent --> Rejected: a check fails (the relay never sends an object twice)
  Accepted --> Replayed: the same header again within exp plus skew
  Replayed --> [*]: 401, the cti is already recorded
  Accepted --> Expired: exp plus skew passes
  Rejected --> [*]
  Expired --> [*]: 401 on any later presentation
```

**Every HTTP request is signed with a header of its own**, a fresh `cti` each: the handshake (`initialize` or
`server/discover`), each page of `tools/list`, `tools/call`, and the `GET` and `DELETE` that a session of an older MCP revision
may use. The relay never sends the same header twice.

## The header

| | |
|---|---|
| Name | `Tool-Request-Claims` (HTTP header names are case-insensitive; the orchestrator sends it in this spelling). Fixed by this page: not configurable |
| Value | the bytes of **one** tagged `COSE_Sign1` (CBOR tag 18), encoded as **base64url without padding** ([RFC 4648 §5](https://www.rfc-editor.org/rfc/rfc4648#section-5)): the characters `A-Z a-z 0-9 - _`, nothing else, no whitespace, no `=` |
| How many | exactly one header, once. A request with none, or with two, is not signed |
| Size | at most **4096** characters. A receiver refuses a longer value before it decodes it |
| `Authorization` | **absent**. A signed server is sent no bearer; a receiver pays no attention to one |
| Other headers | the server's configured extra `headers` (non-credential routing headers, if any) and the MCP transport's own (`Accept`, `Content-Type`, `Mcp-*`) travel as before and are **not** covered by the signature |
| Query string | the orchestrator **never sends one** (the configuration refuses a URL with a query). A request with a query string is not one the orchestrator signed: refuse it |

A receiver removes the header before it passes the request on, and never logs it: for the 60 seconds or less that it
is valid, it is a credential for exactly one request (once the `cti` rule below is applied).

## The claim object

It is the **claim object** of `cratestack-cose`: a tagged `COSE_Sign1` whose protected header carries the CWT claims, whose
payload is the request binding, and which `cratestack_cose::open_claims` verifies. The format is that crate's, byte for byte
(*verified 2026-11-02*, `cratestack-cose` v0.17.2, `src/claims/{header,sign,open}.rs`, and by the
[tests](signed-tool-requests-v1/time.md#how-this-page-is-kept-true)); the orchestrator writes it with that crate's `sign_claims` (since 2026-11-28, ANR-1342); everything below is fixed by it or by this page.

```text
COSE_Sign1 = #6.18([
  protected   : bstr .cbor {                 ; signed, exactly these entries, in this order
      1  => -19,                             ; alg: Ed25519 (RFC 9864). Nothing else is accepted
      4  => bstr .size 8,                    ; kid: the issuer, see "iss" below
      15 => {                                ; CWT claims (RFC 9597), labels ascending
          3 => tstr,                         ;   aud
          4 => uint,                         ;   exp
          6 => uint,                         ;   iat
          7 => bstr .size 16,                ;   cti
      },
      16 => "application/vnd.vymalo.tool-request.v1+cwt",   ; typ (RFC 9596): the domain separator
  },
  unprotected : {},                          ; always empty
  payload     : bstr,                        ; the request binding (JSON, below)
  signature   : bstr .size 64,               ; Ed25519 over the Sig_structure
])
```

The signature is over the `Sig_structure` of [RFC 9052 §4.4](https://www.rfc-editor.org/rfc/rfc9052#section-4.4), with
`external_aad` **empty**: `["Signature1", protected, h'', payload]`, deterministic CBOR (RFC 8949 §4.2.1: definite lengths,
the shortest head for every number). Ed25519 is deterministic, so the same inputs give the same bytes.

| Claim | Where | Type | Value |
|---|---|---|---|
| **`iss`**, the issuer | the protected header's `kid` (label 4) | 8 bytes | the first 8 bytes of the [RFC 9679](https://www.rfc-editor.org/rfc/rfc9679) COSE key thumbprint (SHA-256) of the orchestrator's Ed25519 public key. The tool server **pins the public key**; the `kid` is how it finds it. See the note below |
| `aud` | CWT claim 3 | text, 1 to 256 bytes | the audience configured for this tool server (`toolServers[].signing.audience`), compared by exact string equality. The tool server's own name for itself, by convention the URL of its MCP endpoint |
| `iat` | CWT claim 6 | unsigned integer | the orchestrator's clock when it signed, whole seconds since the Unix epoch |
| `exp` | CWT claim 4 | unsigned integer | `iat` plus the configured lifetime: **at most 60 seconds**, 30 by default (`toolServers[].signing.ttlSecs`) |
| `cti` | CWT claim 7 | 16 bytes | fresh, random, unique per HTTP request (the operating system's random source) |
| `typ` | protected label 16 | text | exactly `application/vnd.vymalo.tool-request.v1+cwt`. A change of this page that is not compatible is a new `typ`, `…v2+cwt`, never an edit |

**There is no separate `iss` claim, on purpose.** `cratestack-cose`'s claim object accepts only `aud`, `exp`, `iat` and `cti` in
the CWT claims and refuses any other label, so an `iss` there would make every object `Malformed`. The issuer *is* the key: the
`kid` names the key the tool server pinned, and a signature that verifies under a pinned key is a statement by whoever holds it.
Do not put a second issuer name in the payload; two names for one thing are two things to disagree.

### The payload: the request binding

A UTF-8 JSON object with **exactly these five members, written in this order with no whitespace**. The signature covers the bytes, so a
receiver parses what was signed and needs no canonical form (the order is not checked); it **must** refuse an object with another member, a
missing one, a member twice, or a member of another type.

| Member | Type | Value |
|---|---|---|
| `method` | string | the HTTP method of the request: `POST`, `GET` or `DELETE` (upper case) |
| `path` | string | the **path** of the request target as sent: the path of `toolServers[].url`, starting with `/`, percent-encoding as sent, no query, no fragment (an empty path is `/`). At most 512 bytes |
| `body_sha256` | string | the SHA-256 of the **exact bytes of the request body**, as 64 lower-case hexadecimal characters. See [the digest](#the-body-digest) |
| `thread` | string | the id of the thread the call is made for: a UUID, lower case, hyphenated, 36 characters |
| `owner` | string | the **owner of that thread**: the identity the orchestrator holds for it (`ToolCtx.owner`: the trimmed, lower-cased e-mail it authenticated), 1 to 320 bytes, compared byte for byte |

`owner` is the person on whose behalf the tool runs, *as the orchestrator knows them*. It is the orchestrator's assertion and
the tool server trusts it exactly as far as it trusts the key (see [Security notes](signed-tool-requests-v1/time.md#security-notes)). It is **not** the agent, and not whoever
asked an agent to ask another agent: the relay always signs the thread's owner. `thread` identifies the conversation, for audit
and for tools that are scoped to one; it is not an authorisation input by itself.

### The body digest

`body_sha256` is `hex(SHA-256(body))` where `body` is **the bytes of the HTTP message body exactly as they are sent on the wire**:

- for the MCP `POST`, the JSON-RPC message the relay serialised once, before sending (the relay signs the very buffer it sends; it
  does not sign a value that is serialised again afterwards). No `Content-Encoding` is used, so a request that has one is
  refused;
- for a `GET` or a `DELETE`, the body is empty and the digest is that of zero bytes,
  `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`.

A receiver hashes **the bytes it received**, before it parses them as JSON, and compares the two digests in constant time. A
receiver that parses first and hashes a re-serialisation will fail on every request whose spacing it changed.

## More of this page

These sections are on pages of their own:

- [Time](signed-tool-requests-v1/time.md#time)
- [Replay](signed-tool-requests-v1/time.md#replay)
- [What a tool server must check](signed-tool-requests-v1/time.md#what-a-tool-server-must-check)
- [Keys and rotation](signed-tool-requests-v1/time.md#keys-and-rotation)
- [What the orchestrator does when it cannot sign](signed-tool-requests-v1/time.md#what-the-orchestrator-does-when-it-cannot-sign)
- [Worked example](signed-tool-requests-v1/time.md#worked-example)
- [Security notes](signed-tool-requests-v1/time.md#security-notes)
- [How this page is kept true](signed-tool-requests-v1/time.md#how-this-page-is-kept-true)
- [Verified and unverified (2026-11-02)](signed-tool-requests-v1/verified-and-unverified-2026-11-02.md#verified-and-unverified-2026-11-02)
