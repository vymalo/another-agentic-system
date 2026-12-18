# A plan is read, never answered

A plan is **read, never answered**. A surface with a `plan-` id that holds something the person can answer is refused (**rule `action`**, "is a plan, which holds nothing the person can answer or send"): a `Choices`; a basic `TextField` or `CheckBox`, **with or without an action**; a basic `Button` whose action is an `event` the agent would receive. A `Button` that only opens a link (`functionCall` `openUrl`) or only puts a message in the box (`userMessage`) sends nothing and is allowed. The usual plan is a `Column` of a `Text` and a `Checklist`. The agent sends it **whole** each time, under one id:

```json
[
  {"version": "v0.9.1", "createSurface": {"surfaceId": "plan-run-7", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}},
  {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-run-7", "components": [
    {"id": "root", "component": "Column", "children": ["steps"]},
    {"id": "steps", "component": "Checklist", "title": "Plan", "items": [
      {"label": "Read the failing test", "state": "done"},
      {"label": "Fix the parser", "state": "doing", "note": "The second branch of `parse_group`"},
      {"label": "Port it to the CLI", "state": "dropped", "note": "Out of scope: the CLI does not parse"},
      {"label": "Open the pull request", "state": "todo"}
    ]}
  ]}}
]
```

**What an agent sends:** the whole surface each time, a `createSurface` and an `updateComponents` (changed components or all), under one id. The client reads the last copy ([rule 2](surface-again.md)).
