# Vectors for the copies of a form

Rule 3 on a form (`answered`: one form's copies and the person's messages in transcript order. `result`: each copy `answered` or `open`.; the block holds **4 cases**):

```json answered
[
  {"because": "a form and the person's message after it: answered", "items": ["A", "person"], "result": ["answered"]},
  {"because": "a copy of an answered form that came after the person's message is open: it belongs to the copy", "items": ["A", "person", "B"], "result": ["answered", "open"]},
  {"because": "two copies and then the person: both are answered", "items": ["A", "B", "person"], "result": ["answered", "answered"]},
  {"because": "a form with nobody after it: open", "items": ["A"], "result": ["open"]}
]
```
