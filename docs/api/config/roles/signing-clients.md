# auth.signingClients at intake

A prompt from a listed client, or from a token that names no client at all (fail closed), is checked at intake. The web is a client like any other. A new user message without a valid `Prompt-User-Signature` envelope is a **403** before anything is written. The message is a `resume` entry for an answer and the request for `startChildSession`. The refusals are:

- `prompt_signature_invalid`: missing or malformed, a `p` that is not the request's, or an `iat` more than 60 s ahead;
- `prompt_signature_expired`: an `iat` more than 300 s old.

An attach, a cancel and an A2UI action are never checked. No cryptography happens here, and the rule that a `production` profile refuses an empty list is not built yet. **A listed client must send the envelope** in `Prompt-User-Signature`, since the orchestrator signs nothing. The default lists none and the web sends none yet, so it is not listed.
