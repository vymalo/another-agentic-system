# Thread as Markdown: interfaces and form answers

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

| Part | Rule |
|---|---|
| Interfaces | A surface of the [UI catalog](../ui-catalog-v1.md) is `*[Interface: <types>]*`, once per surface id, in the turn that first shows it. When it holds a `Choices`, one list of its questions follows (`- <question>`). The catalog has no text fallback for a component. `<types>`: [the placeholder](interface-placeholder.md). A later turn that only updates the surface writes nothing. |
| A form answer | A `ui_action` whose `context.answers` has the [answer shape](../ui-catalog-v1.md) is a person's section. For each answer: `**<question>**` and the answer as a block quote, then `**Note**` and the note as a quote when there is one. The answer is the chosen option labels, `Other: <text>` and the typed text joined by `, `, or `No answer`. Question and labels are read from the surface's earlier operations (the id and raw value if absent). Any other action is `*Used <name> on an interface.*`, the name a code span. |
