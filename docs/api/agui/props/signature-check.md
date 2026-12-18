# Prompt signature: checks and refusals

A deployment that lists the caller's OAuth client in `auth.signingClients` (the token's `azp`, else its `client_id`) **requires** the header. It is needed on the new user message, or on the `resume` entry that carries an answer. A token that names neither claim is one of them: it fails closed. The web is a client like any other, and is not listed by default. The orchestrator signs nothing: a listed client must send the envelope.

## Refusals

All **403** before the stream, with nothing written:

| Code | When |
|---|---|
| `prompt_signature_invalid`, `reason: invalid` | The header is missing, duplicated, blank, not text or malformed; not a `COSE_Sign1` of the profile; `p` is not the request's; or `iat` is more than 60 s ahead |
| `prompt_signature_expired`, `reason: expired` | `iat` is more than 300 s old |

An **attach, a cancel and an A2UI action** write no message of the person's and are never refused for it. A binding over 1 KiB (an unknown `resume` `interruptId` can make one) is **400**, with nothing written.

