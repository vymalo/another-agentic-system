# A2A extension: prompt statement (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/prompt-statement/v1`
- **Status:** ⚠️ partial · changed 2026-12-03 by the owner: the orchestrator signs **no** statement of its own. It checks the person's device-signed envelope at intake without cryptography and forwards the envelope and its binding. Adam's side follows in adam-rs. The gateway's verifier is not built here.
- **Defined by:** adam-rs (ADR 0077) writes the agent's wire; this page is the orchestrator's side. **Used by:** an agent whose model calls are signed or billed per person, adam's coder under `MODEL_AUTH=injector`.
- **Gone:** the old `statement` member, its signer and the `promptStatement` configuration section, with no legacy mode ([ADR 0087](../architecture/09-architecture-decisions.md)).

## The card and activation

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/prompt-statement/v1", "required": false}
```

An agent that does not list it is plain A2A and gets **no metadata at all**. The card is read on every send; an unreadable card, or a different URI, is "not listed" (fail closed, [ADR 0008](../architecture/09-architecture-decisions.md)).

An agent that hands on the statement of a shared project's owner says so in `params`: `{"pledge": true}`, the boolean. An agent that does not gets no message of a project's chat ([the message](prompt-statement-v1/message.md#in-a-chat-of-a-shared-project)).

The URI goes in `A2A-Extensions` and the message's `extensions`, only for an agent whose live card lists it.

More: [purpose and roles](prompt-statement-v1/roles.md), [the message](prompt-statement-v1/message.md), [what the orchestrator checks](prompt-statement-v1/checks.md), [the build](prompt-statement-v1/build.md), [security](prompt-statement-v1/security.md).
