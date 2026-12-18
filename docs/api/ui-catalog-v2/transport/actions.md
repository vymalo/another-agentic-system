# Actions

A person's gesture goes back as an A2UI v1.0 action on the same A2A task. It travels in a data part of media type `application/a2ui+json`, set on the part and in `metadata.mimeType`:

```json
{"data": [{"version": "1.0", "action": {
  "name": "answer",
  "surfaceId": "s1",
  "sourceComponentId": "db-form",
  "timestamp": "2026-11-19T10:00:00Z",
  "context": {"answers": [{"id": "db", "values": ["pg"]}]}}}],
 "kind": "data",
 "metadata": {"mimeType": "application/a2ui+json"}}
```

- **Exactly five members:** `name`, `surfaceId`, `sourceComponentId`, `timestamp` (RFC 3339) and `context` (an object). A2UI v1.0 also defines an optional `userMessage` and `metadata`; **neither is ever forwarded**. A line an agent wrote for a click goes in the message box unsent. It is never the person's words (ADR 0013 rule 7; ADR 0075 decision 4, proposed).
- The limits are v1's: 256 bytes for each of the three strings, 16 KiB for `context` ([actions](../../agui/a2ui/actions.md)).
- An action on a surface whose operations are not `"1.0"` is refused with **422** before anything is written ([before the cutover](../web/before-the-cutover.md)).
- **A Choices answer** keeps v1's `context`, `{answers: [{id, values, other?, text?}], note?}`, in question order ([the answer](../../ui-catalog-v1/answers/answer.md), [receiving](../../ui-catalog-v1/answers/receiving.md)).
