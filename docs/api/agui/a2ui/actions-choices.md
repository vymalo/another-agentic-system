# The Choices answer

The `Choices` component of the web's catalog ([`ui-catalog-v1.md`](../../ui-catalog-v1/answers/answer.md)) asks several questions at once and sends **one** action for all of them.

- `name` is the component's `action.event.name` (default `answer`); `sourceComponentId` is its id.
- `context` is `{"answers": [{"id": "db", "values": ["pg"]}, {"id": "auth", "values": [], "other": "Keycloak"}, {"id": "name", "values": [], "text": "Quokka"}], "note": "by Friday"}`.
- One entry per question, in question order. `other` only for a question that allows it, at most 500 characters. `text` only for a typed question, at most 500 or 2,000. `note` only when the form has a free box and it is not empty, at most 2,000. The whole stays inside the 16 KiB of `context`; the web does not send one that does not.
- The orchestrator treats it as any action; the `vymalo.action` activity carries the same `context`.

A client may show an action whose `context.answers` has this shape as **the person's answer**, not as a step. The web draws a "Your answers" bubble above the agent's turn (question, chosen labels, words typed, note, resolved from the surface the action names, else the ids and values).

The five question kinds of catalog version 7 answer in the same shape, for example `{"id": "budget", "values": ["250.5"]}`: a yes or no, a decimal string, a whole number, a day `YYYY-MM-DD`, or every option of a `rank` in the person's order. The orchestrator does not read them; the agent that asked checks them again ([receiving](../../ui-catalog-v1/answers/receiving.md)).
