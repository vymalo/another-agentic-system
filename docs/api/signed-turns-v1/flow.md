# Signed turns (v1): the flow

Part of [A2A extension: signed turns (v1)](../signed-turns-v1.md).

![Signing, verifying and forking](flow.svg)

## Activation

The URI goes in `A2A-Extensions` and `message.extensions` on a message to an agent whose live card lists it, and never to one that does not.

## What happens to a message's rows

| Case | Outcome |
|---|---|
| The card lists no `signed-turns/v1` | Plain A2A: no activation, no rows |
| The card lists it, params well formed | The URI is sent with each message |
| The agent sent none (or listed the URI and sent no rows) | Unverified |
| Every row passes and matches the message and steps | Verified; stored with the message, never in a frame |
| Rows pass but the text or a step differs | Unverified |
| A row fails | Refused, reason logged; the message and its steps are shown as unverified |
| A fork | Carries the rows up to its point; adam verifies and signs again under the new run, or refuses with `-32602` and the fork continues as text |
