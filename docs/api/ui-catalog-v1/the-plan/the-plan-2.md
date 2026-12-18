# A2A extension: UI catalog (v1): The plan (2 of 13)

[All parts](../the-plan.md)

A plan is **read, never answered**: nothing in it sends or asks anything. A surface with such an id that holds something the person can answer is refused (**rule `action`**, "is a plan, which holds nothing the person can
answer or send"). In this catalog that is: a `Choices`; a `TextField` or a `CheckBox` of the basic catalog, an input, **with or without an action**;
and a basic `Button` whose action is an `event` the agent would receive. A `Button` that only opens a link (`functionCall` `openUrl`) or only puts a
message in the box (`userMessage`) sends nothing to the agent and is allowed. What else it holds is up to the
agent; the usual plan is a `Column` of a `Text` and a `Checklist`. The agent sends it **whole** each time it changes, with the same id:
