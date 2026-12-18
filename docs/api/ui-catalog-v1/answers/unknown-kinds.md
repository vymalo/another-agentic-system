# When a client meets a kind it does not know

**When a client meets a kind it does not know,** it refuses the **whole surface**, visibly, as [the web's rules](../web/web-rules.md) say. **This is the `schema` refusal, never the "needs a newer version" placeholder.** That placeholder is for a *component* the client lacks. A `type` is a member of a component it has. So an unknown `type` is `schema` even when the thread's version is higher (the `"type": "slider"` case). The reason names the place (`questions.1.type`). The client **never guesses** a control. The person then answers **in words, by a message**. So one rule binds an agent that asks with these kinds. **Every `question` is a complete sentence a person can answer in a message**, with options or bounds in `help`. **A message sent while the ask is open is the answer to the whole form**.

Vectors, `surfaces`: the thread's catalog version, a question, and what a client of version 7 does:

```json surfaces
[
  {"threadVersion": 7, "question": {"id": "q", "question": "Q?", "type": "confirm"}, "result": "drawn"},
  {"threadVersion": 6, "question": {"id": "q", "question": "Q?", "type": "confirm"}, "result": "drawn"},
  {"threadVersion": 99, "question": {"id": "q", "question": "Q?", "type": "slider"}, "result": "refused:schema"},
  {"threadVersion": 6, "question": {"id": "q", "question": "Q?", "type": "slider"}, "result": "refused:schema"},
  {"threadVersion": 7, "question": {"id": "q", "question": "Q?", "type": "single", "options": [{"value": "a", "label": "A"}, {"value": "b", "label": "B"}]}, "result": "drawn"}
]
```
