# A2A extension: model pick (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/model-pick/v1`
- **Status:** ✅ built · proposed 2026-11-23. Built on the orchestrator (card read, activation, checks, typed `422`s, log, thread default) and on the web (chips drawn from `AgentInfo.pick`). Built in adam since adam-rs `9f90f1e6`, when its profiles name models. A `dev/` mock lists both, and `cargo xtask dev e2e pick-real` proves the chain on the real image. Decided in [ADR 0086](../architecture/09-architecture-decisions.md).
- **Served by:** an agent whose card lists it. **Used by:** the orchestrator and the web.
- **Effort** is not this extension: it is adam's `reasoning/v1` (`https://agents.vymalo.com/a2a/extensions/reasoning/v1`, `params {efforts, default?}`, `metadata[URI] = {"effort": "<level>"}`), used as it stands.

## The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/model-pick/v1",
 "required": false,
 "params": {"choices": [{"id": "fast", "label": "Fast", "endpoint": "frontier"},
                        {"id": "deep", "label": "Deep", "endpoint": "deep-endpoint"}],
            "default": "fast"}}
```

`id` is a neutral alias the agent defines (1 to 64 characters of `a-z0-9._-`), never a provider model id, and carries no price.

More: [the card's `endpoint`](model-pick-v1/endpoint.md), [the agent's own model](model-pick-v1/efforts.md), [levels of a picked model](model-pick-v1/levels.md), [the message and refusals](model-pick-v1/message.md), [a person's own model](model-pick-v1/own.md), [storage](model-pick-v1/stored.md), [conformance](model-pick-v1/conformance.md).
