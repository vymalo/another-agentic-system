# A2A extension: identity (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/identity/v1`
- **Status:** ⚠️ partial · accepted 2026-11-24 ([ADR 0064](../architecture/09-architecture-decisions.md)). **Slice 2 of 4 is built:** the signed assertion, the keys at `GET /identity/v1/jwks.json`, the `person` section of the configuration, and the send. **The first part of slice 3 is built:** the account store, the GitHub adapter and the procedures that link an account (the [`links`](config/people/links.md) section). A deployment that sets `links` and names an agent with `claims: [github]` now sends `links.github`. **The last slice is built (2026-12-14):** [the lease of the person's GitHub token](person-v1/the-lease.md) and the lease key of each agent. **Not built yet:** the coder's side of ADR 0072, which redeems it.
- **Defined by:** the orchestrator. **Used by:** agents that must know who the person is, the coder first.
- **Not the `person` member of [`thread-tools/v1`](thread-tools-v1/the-message.md#the-person-member).** That member is what the person said in the thread. This extension is who the person is.

## Purpose

An agent that acts for a person must know who they are without being handed their e-mail. The orchestrator sends a short-lived signed assertion with each message. The assertion holds a pseudonym that is stable for one person and one agent. The agent checks the signature against keys the orchestrator publishes.

The assertion is a statement, not a permission. The agent decides what to do with it.

## Who does what

| Part | Does |
|---|---|
| **Orchestrator** | Signs one assertion for each message, for agents whose live card lists the extension. Publishes the public keys. Reads the person's GitHub link at the send when the deployment names the agent. |
| **Agent** | Lists the extension in its card. Verifies the assertion against the keys at `iss`. Refuses an assertion that fails any rule below. |
| **Deployment** | Names the agents that may be told more than the pseudonym (`person.agents`) and holds the keys (`person.signing`). |

## The card

The agent lists the exact URI in `capabilities.extensions`. Its `params` may hold:

| Param | Meaning |
|---|---|
| `required` | A boolean. When `true`, the orchestrator does not send a message it cannot give an assertion to. |
| `claims` | A list of words. Today only `github`. An agent that does not ask for a claim is not given it. |

The orchestrator sends the assertion only when the URI matches exactly and the params are well formed. A card that lists it badly is treated as not listing it. A card that lists it with `required: true` and cannot be served makes the message fail, and nothing is sent. Otherwise the agent gets the plain message and the orchestrator logs a warning.

## The message

The orchestrator adds the URI to `A2A-Extensions` and puts the assertion in the message metadata under the URI, as an object. `assertion` is the token. `expiresAt` is its end as a UTC timestamp. Nothing about the person goes in the text.

```mermaid
sequenceDiagram
  accTitle: Identity: A2A extension
  accDescr: A sequence diagram between Orchestrator, Agent and the keys route. The orchestrator reads the card, signs an assertion, sends it, and the agent verifies it against the published keys.
  autonumber
  participant O as Orchestrator
  participant A as Agent (card lists identity/v1)
  participant K as GET /identity/v1/jwks.json

  O->>A: read the card (live, for this call)
  A-->>O: capabilities.extensions: identity/v1, params {claims: [github]}
  O->>O: derive the pseudonym, build the claims, sign with the current key
  O->>A: SendMessage, A2A-Extensions: identity/v1, metadata {assertion}
  A->>K: fetch the keys (cached for minutes)
  K-->>A: the public keys, by kid
  A->>A: check typ, alg, kid, signature, iss, aud, time, jti
```

## The assertion

A JWS in compact form. The header is `{"alg":"EdDSA","typ":"person+jwt","kid":"<id>"}`. The signature is Ed25519. An agent refuses any other `alg`, any other `typ`, and any `kid` it cannot find in the keys.

The claims come in this order:

| Claim | Meaning |
|---|---|
| `iss` | The orchestrator's address, `person.issuer`. The keys are at `{iss}/identity/v1/jwks.json`. |
| `aud` | The agent's card URL. An agent refuses an assertion made for another card. |
| `sub` | The pseudonym, 43 characters of base64url. |
| `thr` | The thread id. |
| `job` | The job number in the thread. |
| `caller` | `main` for the addressed agent, `ask:<n>` for an agent asked by another. |
| `depth` | 0 for `main`, the ask depth otherwise. |
| `jti` | The message id. One assertion per message. |
| `iat`, `exp` | Seconds since the epoch. `exp - iat` is `person.assertionTtlSecs`, 300 by default. |
| `links` | Optional. Only `links.github`, below. |

An agent accepts an assertion from 30 seconds before `iat` to 29 seconds after `exp`. It remembers `jti` until then and refuses a second use.

`links.github` is `{"state":"linked","id":<number>,"login":"<name>"}` or `{"state":"needs_relink"}`. It is present only when all four hold. The person linked an account, the card asks for `github`, the deployment names the agent with `claims: [github]`, and the message carries a person. An agent never told "linked" or "needs_relink" must not assume "never linked".

### The pseudonym

`sub = base64url(HMAC-SHA256(subjectKey, "identity/v1" 0x00 agent-id 0x00 owner))`, with no padding. It is derived, so the orchestrator keeps no table, and it differs per agent, so two agents cannot join their records of one person. The e-mail never leaves the orchestrator. `person.subjectKey` is never rotated: a new key makes a new person of everyone to every agent.

## The keys

`GET {iss}/identity/v1/jwks.json` answers `200` with a JWK set (`application/jwk-set+json`). Each key is `{"kty":"OKP","crv":"Ed25519","x":…,"kid":…,"alg":"EdDSA","use":"sig"}`. The route needs no token. The `Host` header must be one the thread-tools surface accepts, else the answer is `421`. The response says `Cache-Control: public, max-age=300`. Only the current key signs, and every key in `person.signing.keys` is published. To rotate, add the new key and make it current. Drop the old one after the longest assertion it signed has expired.

The keys are not the HMAC key of the thread-tools token. That key never leaves the orchestrator and is refused as `person.subjectKey`.

## What is refused

- A deployment with no `person` section sends no assertion and serves no keys.
- A card that does not list the exact URI, or lists it with malformed params, gets the plain message.
- A card with `required: true` that cannot be served: the message is not sent.
- A link store that cannot answer at the send fails the send, which is retried. It is never reported to the agent as "unlinked".
- An agent the deployment does not name gets the pseudonym only, whatever its card asks.
- A key that is not an Ed25519 PKCS#8 PEM stops the process at startup. So does a subject key under 32 bytes or equal to another secret. The error names the key and never its text.

## Known-answer vectors

The keys here are made up for the tests. The Ed25519 seeds are the bytes 0 to 31 (`k1`) and 32 to 63 (`k0`). The subject key is `test-only-subject-key-0123456789abcdef`. The issuer is `https://orchestrator.example.test`, the audience is `https://coder.example.test/.well-known/agent-card.json`, the thread is `4fbcd5b6-5c1e-4d57-9b1e-0a6f4a9d2c11`, `job` is 3, `iat` is 1800000000 and the lifetime is 300 seconds.

The pseudonym of the owner `ada` for the agent `coder`:

```text
eS0NJsWmblsDIjjX9E61HizRvt6CSp6neMmNVf7ZraQ
```

The keys, with `k1` current:

```json
{"keys":[{"kty":"OKP","crv":"Ed25519","x":"A6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg","kid":"k1","alg":"EdDSA","use":"sig"},{"kty":"OKP","crv":"Ed25519","x":"Kay64UG8yvCyLhqU000LxzYeUm0L_hLIl5S8kyKWbdc","kid":"k0","alg":"EdDSA","use":"sig"}]}
```

The main caller, `jti` `msg-0001`, no links:

```text
{"iss":"https://orchestrator.example.test","aud":"https://coder.example.test/.well-known/agent-card.json","sub":"eS0NJsWmblsDIjjX9E61HizRvt6CSp6neMmNVf7ZraQ","thr":"4fbcd5b6-5c1e-4d57-9b1e-0a6f4a9d2c11","job":3,"caller":"main","depth":0,"jti":"msg-0001","iat":1800000000,"exp":1800000300}
eyJhbGciOiJFZERTQSIsInR5cCI6InBlcnNvbitqd3QiLCJraWQiOiJrMSJ9.eyJpc3MiOiJodHRwczovL29yY2hlc3RyYXRvci5leGFtcGxlLnRlc3QiLCJhdWQiOiJodHRwczovL2NvZGVyLmV4YW1wbGUudGVzdC8ud2VsbC1rbm93bi9hZ2VudC1jYXJkLmpzb24iLCJzdWIiOiJlUzBOSnNXbWJsc0RJampYOUU2MUhpelJ2dDZDU3A2bmVNbU5WZjdacmFRIiwidGhyIjoiNGZiY2Q1YjYtNWMxZS00ZDU3LTliMWUtMGE2ZjRhOWQyYzExIiwiam9iIjozLCJjYWxsZXIiOiJtYWluIiwiZGVwdGgiOjAsImp0aSI6Im1zZy0wMDAxIiwiaWF0IjoxODAwMDAwMDAwLCJleHAiOjE4MDAwMDAzMDB9.gJrS7wfgsJk1KCYOgywN-zmLeYDEzNTx0kYk1UXWzIXfYoCZ0ELNoL7aqBXxfRUQLwOnWySGhfADPFSe46Z0Dg
```

An asked agent (`ask:2`, depth 1), `jti` `msg-0002`, with a linked account:

```text
{"iss":"https://orchestrator.example.test","aud":"https://coder.example.test/.well-known/agent-card.json","sub":"eS0NJsWmblsDIjjX9E61HizRvt6CSp6neMmNVf7ZraQ","thr":"4fbcd5b6-5c1e-4d57-9b1e-0a6f4a9d2c11","job":3,"caller":"ask:2","depth":1,"jti":"msg-0002","iat":1800000000,"exp":1800000300,"links":{"github":{"state":"linked","id":583231,"login":"octocat"}}}
eyJhbGciOiJFZERTQSIsInR5cCI6InBlcnNvbitqd3QiLCJraWQiOiJrMSJ9.eyJpc3MiOiJodHRwczovL29yY2hlc3RyYXRvci5leGFtcGxlLnRlc3QiLCJhdWQiOiJodHRwczovL2NvZGVyLmV4YW1wbGUudGVzdC8ud2VsbC1rbm93bi9hZ2VudC1jYXJkLmpzb24iLCJzdWIiOiJlUzBOSnNXbWJsc0RJampYOUU2MUhpelJ2dDZDU3A2bmVNbU5WZjdacmFRIiwidGhyIjoiNGZiY2Q1YjYtNWMxZS00ZDU3LTliMWUtMGE2ZjRhOWQyYzExIiwiam9iIjozLCJjYWxsZXIiOiJhc2s6MiIsImRlcHRoIjoxLCJqdGkiOiJtc2ctMDAwMiIsImlhdCI6MTgwMDAwMDAwMCwiZXhwIjoxODAwMDAwMzAwLCJsaW5rcyI6eyJnaXRodWIiOnsic3RhdGUiOiJsaW5rZWQiLCJpZCI6NTgzMjMxLCJsb2dpbiI6Im9jdG9jYXQifX19.hqq0C0ATPLChQQaBd3u2GCbkF7QKiC1b_ByEmzmbihpzm9ZkPRSOo4jI2AYRqiKWGVP9sRwrwd_slEVzHI5BCw
```

The tests `crates/identity/tests/vectors.rs` check these exact strings.

## The lease

An agent may lease the person's GitHub token for a few minutes. It needs a lease key and the assertion of a job that runs now. The call is `POST {iss}/thread-tools/{threadId}/person/lease`. The page [the lease](person-v1/the-lease.md) holds the request, the checks, the answer and the refusals.

## Configuration

The section is [`person`](config/people/person.md). It needs `threadTools.url` and `threadTools.secret`, because the keys are served on the thread-tools surface.

## Security

The threat note of the change that built this slice is in its pull request. In short, the algorithm and `typ` are fixed. The audience binds an assertion to one card. The lifetime is minutes. The pseudonym leaks nothing. A link-store failure never turns into "unlinked". No key, owner or token is written to a log or an event.
