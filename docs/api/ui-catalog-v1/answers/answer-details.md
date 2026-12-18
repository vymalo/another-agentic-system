# Choices answers: empty values, size, an example

A question not required and left alone has `values: []`: that is how "did not answer" looks for every kind; a required question is never sent empty. An untouched optional `rank`, or a cleared optional `confirm`, `scale`, `number` or `date`, is `[]`. Words are trimmed. Version 2 to 4 answers are the same shape with the new members absent. The chat shows the action as the person's answer, not a step.

```json answers
{"context": {"answers": [
  {"id": "ship", "values": ["no"]},
  {"id": "budget", "values": ["250.5"]},
  {"id": "nps", "values": []},
  {"id": "when", "values": ["2026-12-15"]},
  {"id": "order", "values": ["risk", "speed", "cost"]}
]}}
```

Eight questions of long values can pass the 16 KiB of `context` an action may carry ([actions](../../agui/a2ui/actions.md)). The web then does not send and says so in the message box's error line. Keep a form small. An adam-rs agent reads the answer as lines: `- db: pg`, `- auth: other: "Keycloak"`, `- name: text: "Quokka"`, and `Note: "Before Friday, please"`.
