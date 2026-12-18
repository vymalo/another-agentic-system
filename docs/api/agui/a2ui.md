# A2UI over AG-UI

## A2UI (generative UI)

- **Status:** ✅ built · **v1.0 only** ([the index](../extensions.md#the-table))

An agent's result is sometimes an interface: a form that answers its question, a card, a button that opens the pull request. ADR 0013 chose [A2UI](https://a2ui.org/) for it, end to end over standards. The path is: **agent → A2A (A2UI extension) → orchestrator → AG-UI `a2ui-surface` activity → web**, and the user's action the other way. The orchestrator relays; the renderer, and the rules only a renderer can enforce (vocabulary, expansion, links), are the web's (ADR 0013).

This describes A2UI v1.0 and nothing older. The hard cutover (ADR 0075) has its contract in [`ui-catalog-v2.md`](../ui-catalog-v2.md). It needs the card entry `https://a2ui.org/a2a-extension/a2ui/v1.0`, `a2uiRendererCapabilities` keyed `"1.0"`, no surface in a turn without them, and actions with five members only ([section 5](../ui-catalog-v2/transport/message.md)). A `v0.9.1` agent is a card that speaks no A2UI to this build: it is sent no capabilities and draws nothing.

- Protocol: [what A2UI v1.0 says](a2ui/protocol.md), [on AG-UI](a2ui/protocol-agui.md), [capability detection](a2ui/capability.md), [the envelope check](a2ui/envelope.md)
- Surfaces: [in the projection](a2ui/surfaces.md), [sent again](a2ui/surfaces-again.md)
- Actions: [the flow](a2ui/actions.md), [input rules and delivery](a2ui/actions-delivery.md), [the Choices answer](a2ui/actions-choices.md)
- Threat model: [inputs](a2ui/threat-model.md), [forgery and floods](a2ui/threat-model-2.md)
