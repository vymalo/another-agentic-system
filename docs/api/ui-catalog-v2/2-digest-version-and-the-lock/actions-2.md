# A2A extension: UI catalog (v2): 2. Digest, version and the lock (13 of 15)

[All parts](../2-digest-version-and-the-lock.md)

- **Exactly five members:** `name`, `surfaceId`, `sourceComponentId`, `timestamp` (RFC 3339) and `context` (an object).
  A2UI v1.0 also defines an optional `userMessage` and `metadata` on an action; **neither is ever forwarded**. A line an
  agent wrote for a click is put in the message box unsent, never sent as the person's words, inside an action or outside
  it (ADR 0013, rule 7; ADR 0075, decision 4, proposed).
- The limits are v1's: 256 bytes for each of the three strings, 16 KiB for `context` ([`agui.md`](../../agui/actions/a2ui-generative-ui-continued.md#actions)).
- An action on a surface whose operations are not `"1.0"` is refused with **422** before anything is written
  ([section 9](../8-what-the-web-does-with-a-surface/9-surfaces-from-before-the-cutover.md#9-surfaces-from-before-the-cutover)).
- **A Choices answer** keeps v1's `context`, `{answers: [{id, values, other?, text?}], note?}`, in question order
  ([Choices answers](../../ui-catalog-v1/4-in-the-log/choices-answers.md#choices-answers), [receiving an answer](../../ui-catalog-v1/receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer)).
