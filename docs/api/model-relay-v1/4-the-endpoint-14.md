# A2A extension: model relay (v1): 4. The endpoint, part 14

Part 14 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

| Key | Default | Meaning |
|---|---|---|
| `auth.roles.<role>.models` | all | The model ids a role may use or pick (an id that does not exist is exit 78). |

## 10. Security

- **No model key in A2A.** The message holds a token that opens one thread's relay for hours and nothing else. The upstream key is in the orchestrator's configuration only, never in a response, a header or an error.
- **A leaked token spends the person's budget** until it expires: that is what the budget bounds. It names no model the person could not use.
- **The upstream is the deployment's.** The agent chooses neither the URL, the path nor the headers. The two routes are fixed, no redirect is followed, a query string is dropped.
- **The relay does not execute or inspect a tool call or a reasoning text.** It only counts tokens.
- **A relay is a point every call passes**: its pods carry the agents' streams, add a hop and are a dependency; the relay fails the call, never the thread.

Next: [What the build changes](4-the-endpoint-15.md).
