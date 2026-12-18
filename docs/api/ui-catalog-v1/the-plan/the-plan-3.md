# A2A extension: UI catalog (v1): The plan (3 of 13)

[All parts](../the-plan.md)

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

**Where the person finds it.**

- **In the conversation**, one drawing per stretch of the thread ([rule 4](../a-surface-sent-again/1-the-catalog-continued.md#a-surface-sent-again)): a section named "Plan from <the agent>". The
  newest drawing changes in place as copies arrive; an earlier one stays as it was, under "This plan was updated further down.".
