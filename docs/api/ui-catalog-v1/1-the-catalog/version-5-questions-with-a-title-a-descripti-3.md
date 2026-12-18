# A2A extension: UI catalog (v1): 1. The catalog (12 of 13)

[All parts](../1-the-catalog.md)

The schema of `Choices` is written once, in [version 7](../the-choices-schema-as-the-catalog-holds-it/1-the-catalog-continued.md#the-choices-schema-as-the-catalog-holds-it), which only adds to it:
every Choices of version 5 is a Choices of version 7 and reads and answers as it did.

Rules JSON Schema cannot say, checked by the web's validator (a refusal of the whole surface, rule `schema`, whose reason
names the question and says what to change) and by the agent before it asks:

- question ids are unique in a Choices, and option values are unique within a question;
- the number of options by `type` (the table above), a picture on every option of an `images` question and on no other,
  and none on a typed question;
- `type: "single"` does not go with `multiple: true`, nor `type: "multiple"` with `multiple: false`; a typed question has
  no `multiple`, `allowOther`, `min` or `max`;
- every `default` is an `option` value (one only, unless several may be chosen), and `min` is at most `max`, which is at
  most the number of choices offered;
- the picture of an option must be the `sha256` of a **kept file of this thread** that has `preview: "image"`, else the
  whole surface is refused with the rule `artifact`, as for an [`Image`](version-3-slice-4-version-2-plus-cards-and-m-2.md#version-4-adr-0032-version-3-plus-image):
  never half drawn.
