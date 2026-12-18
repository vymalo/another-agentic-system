# Signed prompt and identity

## The person's signed prompt (`prompt-statement/v1`)

The live card must list the URI and the message must carry a `SignedPrompt`. The client then writes `{user, binding}` into the message's metadata and activates the URI. It sends both members or no entry: a prompt with no binding is not sent. On `wire: a2a` the client signs nothing and needs no configuration. Test: `tests/prompt_signature.rs`.

## `identity/v1` (ADR 0064)

The adapter signs an assertion for each message of the person's thread when three things hold. The live card lists the exact URI with well-formed params. `A2aConfig.identity` holds an `IdentityIssuer`. The request carries an `IdentityGrant`. It then activates the URI and writes `{assertion, expiresAt}` under it in the metadata.

- A card that lists it badly, or with an unknown claim, is treated as not listing it.
- With `required: true`, a message that cannot carry the assertion is `AgentError::NotSent`; without it the message goes plain and a warning is logged.
- Only `wire: a2a` is touched. Test: `tests/identity.rs`, against the fake agent.
