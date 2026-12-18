# AG-UI binding: A2UI (generative UI) (1 of 14)

[All parts](../a2ui-generative-ui.md)

## A2UI (generative UI)

- **Status:** ✅ built · **v1.0 only** ([the index](../../extensions.md#the-table))

An agent's result is sometimes an interface: a form that answers its question, a card, a button that
opens the pull request. [ADR 0013](../../../architecture/09-architecture-decisions.md) chose
[A2UI](https://a2ui.org/) for it, end to end over standards: **agent → A2A (A2UI extension) →
orchestrator → AG-UI `a2ui-surface` activity → web**, and the user's action the other way. This section
is what the orchestrator does with it. The renderer, and the rules that only a renderer can enforce
(vocabulary, expansion, links), are the web's ([ADR 0013](../../../architecture/09-architecture-decisions.md)).
