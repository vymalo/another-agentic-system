# Identity (v1): the card and the message

Part of [A2A extension: identity (v1)](../person-v1.md).

## The card

The agent lists the exact URI in `capabilities.extensions`. Its `params` may hold:

| Param | Meaning |
|---|---|
| `required` | Boolean. When `true`, the orchestrator does not send a message it cannot give an assertion to |
| `claims` | A list of words, today only `github`. An agent that asks for no claim is given none |
| `project` | Boolean. When `true`, the agent reads the claim [`project`](project.md). Without it, a message of a project carries no assertion |
| `memory` | Boolean. When `true`, the agent reads the claim [`memory`](../memory-v1/learning.md#the-claim). Without it, the claim is left out |

The assertion is sent only when the URI matches exactly and the params are well formed. A card that lists it badly counts as not listing it. With `required: true` and no way to serve it, the message fails and nothing is sent. Otherwise the agent gets the plain message and the orchestrator logs a warning.

## The message

The orchestrator adds the URI to `A2A-Extensions`. It puts an object in the message metadata under the URI: `assertion` is the token and `expiresAt` its end as a UTC timestamp. Nothing about the person goes in the text.

![Sending and checking an assertion](flow.svg)
