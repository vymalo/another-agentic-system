# A2A extensions: the index

Every A2A extension this system defines, and the rules they share. **Start here** to find what an agent can list in its card. An agent that lists none is plain A2A and works: kagent, or any other, needs none of these.

An extension is optional, capability-detected from the agent's live card, never cached, fail closed, and removable without breaking plain A2A ([ADR 0008](../architecture/09-architecture-decisions.md), invariant 2). Its URI is `https://agents.vymalo.com/a2a/extensions/<name>/v1`. A breaking change is a `v2` URI and a new page, never an edit.

## The table

One row per extension, over several pages. Each contract page says who defines and who uses it.

- [The platform's own](extensions-platform.md): UI catalog, thread tools, steps, mentions.
- [Interaction and output](extensions-interaction.md): steer, text stream, usage, A2UI. [Questions and approvals](extensions-asks.md).
- [Tiers and the model relay](extensions-limits.md), [files and uploads](extensions-files.md), [identity and schedules](extensions-identity.md).
- [More of the index](more-extensions.md).

## More

- [Status words](extensions/status-words.md): what each icon means.
- [How they all work](extensions/how-they-work.md): the flow, and what is never silently dropped.
- [Writing one](extensions/writing-one.md).
- The platform's `release-channels/v1` is defined by another-agentic-platform. `agent-registry/v1` is not an A2A extension: it is a linkset the orchestrator reads ([ADR 0022](../architecture/09-architecture-decisions.md)).
