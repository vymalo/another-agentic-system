# AG-UI binding: Locale (3 of 14)

[All parts](../locale.md)

```
POST /agui/agents/coder   forwardedProps: {"vymalo.locale": "fr-FR"}
                          messages: [{role: "user", content: "corrige la page de connexion"}]
→ A2A metadata {"https://agents.vymalo.com/a2a/extensions/locale/v1": {"locale": "fr-FR"}}
```

## Model pick

**Built 2026-11-23, on the orchestrator's side only** ([ADR 0086](../../../architecture/09-architecture-decisions.md),
contract [`model-pick-v1.md`](../../model-pick-v1.md)); adam lists `model-pick/v1` when its profiles name models, which the stack's `chat` does (*verified 2026-11-27*: `compose.yaml`, `dev/model-profiles.json`, `dev/pick-real-e2e.sh`), and the web's chips are built (`web/src/features/pick`).

- **In:** `forwardedProps["vymalo.model"]` (an alias the agent offers: 1 to 64 characters of `a-z0-9._-`) and
  `forwardedProps["vymalo.reasoningEffort"]` (`none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`) on the run that carries
  the message; `null` or no member: none. Each is read on every run, so a value that is not one is **400** before the stream.
  A message that names none is sent with the thread's default (`PATCH /api/threads/{id}`), then the agent's own.
