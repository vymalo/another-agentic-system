# Model relay: 10. Security and build

Part of [model relay (v1)](../model-relay-v1.md). Usage is [ADR 0056](../../architecture/09-architecture-decisions.md); endpoints are ADR 0005 and ADR 0035; an adam agent's calls are carried by ADR 0084 and ADR 0101.

- **No model key in A2A.** The message holds a token that opens one thread's relay for hours and nothing else. There is no upstream key either: the orchestrator signs each call with its own leaf, and only for a message the person signed.
- **A leaked token spends the person's budget** until the job ends or the token expires: what the budget bounds. A stream that is running is cut within ten seconds of the job's end. It names no model the person could not use.
- **The upstream is the deployment's.** The agent chooses neither URL, path nor headers. The two routes are fixed, no redirect is followed, a query string is dropped, and [the members known to name another address](call.md) are refused. A gateway may know others, so it must let no caller choose a model, an address or a credential.
- **The relay does not execute or inspect a tool call or a reasoning text.** It only counts tokens.
- **A role's models hold everywhere.** The ceiling is written on the message and goes with what continues it: a card's action, an approval, an agent that is asked. An asked agent gets no model the person could not use with every agent they may start.
- **Refused calls are bounded only by `maxConcurrentPerThread`.** They cost nothing and do not count towards the job's 10,000 calls.
- **It is served beside the signature check, not under it.** With `server.agentListener.verify` the thread tools want each agent's signature. The relay is for agents that do not sign, so its token is its only check.
- **A relay is a point every call passes:** its pods carry the agents' streams, add a hop and are a dependency. It fails the call, never the thread.

[What the build changed](build.md).
