# Trusted components: the receipt


The client draws its interface and, when the person acts, calls the API with their credentials. The agent gets only the action's **receipt**, in the existing `context`:

```json
{"status": "created", "id": "u-abc1234567", "name": "My search",
 "scopes": ["search.read"], "last4": "a1b2", "version": "3", "where": "vault:my-search#v3"}
```

- It is a `ui_action.context`, logged verbatim and forwarded (`docs/api/agui.md`). No new event or route.
- The action's `surfaceId` is the card's `messageId`, `name` is `submit`, `sourceComponentId` is the component's name. A card is not a surface, so the orchestrator accepts a trusted card's id of this thread with no surface or dialect check. An id that is neither a surface nor a card is still `InputError::UnknownSurface` (422).
- It fits the context bounds: 256 bytes per id, 16 KiB of context.
- No member is a secret. `last4` comes from the API, never derived by the agent or the orchestrator, and only where a suffix is safe. The save records it beside the broker's reference, **not for a key under 12 characters**, an `oauth2` or `none` server, or after revoking. A rename keeps it, a new key replaces it.
- A secret shown once is on the device, from the API's response, never in a frame, log or event (ADR 0083).
