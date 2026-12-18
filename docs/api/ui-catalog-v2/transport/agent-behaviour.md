# What the agent does, and no capabilities, no surface

**Numbers in the metadata** are v1's note. An A2A server may hold them as doubles. So an agent that recomputes a received catalog's digest writes every whole number as an integer first ([v1](../../ui-catalog-v1/transport/message.md)). **What the agent does** is v1's. It turns the catalog into model calls and emits surfaces whose `createSurface` names our `catalogId`. It treats the thread's digest as the version of its copy. It never invents a component the catalog lacks.

## No capabilities, no surface

This extension keeps A2UI v1.0's rule. **An agent MUST treat a message that carries no `a2uiRendererCapabilities` entry for `"1.0"` as a turn in which the screen offers no A2UI. It MUST NOT send A2UI parts (`application/a2ui+json`) in reply.** Activating the extension by the header alone offers no catalog. An entry keyed for another version is ignored (*verified 2026-11-19*, "Capability scoping").

For an adam agent, `ask_user`, `show` and the plan tools draw a surface only when the message that started or resumed the run carried `a2uiRendererCapabilities["1.0"]`. The surface's `catalogId` must be among its `supportedCatalogIds` or `inlineCatalogs`. Otherwise they answer in words (adam-rs ADR 0056, decision 5). A catalog held from an earlier message or `get_ui_catalog` does not offer a surface by itself. The orchestrator still relays any surface it receives (a part is recognised by its media type), so this rule is the agent's.
