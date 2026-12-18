# A2A extension: UI catalog (v1): 1. The catalog (continued) (8 of 8)

[All parts](../1-the-catalog-continued.md)

```json
[
  {"version": "v0.9.1", "createSurface": {"surfaceId": "s1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}},
  {"version": "v0.9.1", "updateComponents": {"surfaceId": "s1", "components": [
    {"id": "root", "component": "Column", "children": ["ask"]},
    {"id": "ask", "component": "Choices", "title": "Before I ship", "questions": [
      {"id": "ship", "question": "Delete the old branch?", "type": "confirm", "default": "no"},
      {"id": "when", "question": "When should it ship?", "type": "date", "minDate": "2026-12-01"}
    ]}
  ]}}
]
```
