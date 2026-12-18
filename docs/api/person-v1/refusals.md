# Identity (v1): refusals and security

Part of [A2A extension: identity (v1)](../person-v1.md); the keys are on [their page](keys.md).

## What is refused

- No `person` section: no assertion, no keys.
- A card that does not list the exact URI, or lists malformed params: the plain message.
- `required: true` that cannot be served: the message is not sent.
- A link store that cannot answer at the send fails the send, which is retried. It is never reported as "unlinked".
- An agent the deployment does not name gets the pseudonym only, whatever its card asks.
- A key that is not an Ed25519 PKCS#8 PEM stops the process at startup. So does a subject key under 32 bytes or equal to another secret. The error names the key, never its text.

## Security in short

Algorithm and `typ` are fixed. The audience binds an assertion to one card. The lifetime is minutes. The pseudonym leaks nothing. No key, owner or token reaches a log or an event.
