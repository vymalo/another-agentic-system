# A2A extension: thread tools (v1): ask_agent, part 6

Part 6 of [A2A extension: thread tools (v1): ask_agent](ask-agent.md).

| Member | Meaning |
|---|---|
| `form` | `true` when the asked agent **showed an interface and then waited** (`input_required` or `auth_required`), or when a claim that re-attached to its task saw it wait (it cannot know what the task drew): it waits for the **person's** answer to a form, and the person cannot see an asked agent's screens. The ask is over, the task is cancelled, and **asking that agent again in this job is refused** ([Refusals](#refusals)): a model never answers a form. Absent otherwise |
| `error` | With a failure: the public reason |

`isError` is true unless the state is `completed`, `input_required` or `auth_required`.

### Refusals

A refusal is a result with `isError: true`, **nothing written**. *As built:* it is the text alone, no `structuredContent`, and
the table is what the endpoint says word for word. A refusal that no row names (the registry's, a store that cannot answer)
is "temporarily unavailable; try again". The `agent.invoke` row says "the person may not use that agent": the roles are
not told.

Next: [part 7](ask-agent-7.md).
