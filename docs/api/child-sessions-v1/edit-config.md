# Child sessions: editing a session's config

Part of [5. Talking to a session](talking.md).

A message to the child context, activated, with an `edit` under the URI. Its parts are not read; send one text part such as "edit".

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
  "edit": {"config": {"maxTurns": 30, "maxOutputTokens": null}}
}}
```

- `config` is a patch. `null` returns an option to the folder's own, a member left out is unchanged, and the patch names at least one member. Its options are those of [`start.config`](start-config.md).
- It is admitted against the helper's bounds at the time of the edit. It may raise an option back up to the bounds, never past them (adam-rs ADR 0054 decision 11).
- `InvalidParams`, nothing written, for any of these:
  - an unknown member or option, a non-integer, or a value out of bounds.
  - a non-object `config`, another member in `edit`, or an empty patch.
  - an edit sent to a parent context or naming a `taskId`.
- A **working** session takes it at the round's next step: options that act at the next model call apply there, others from the next round. An **idle** session's edit is a round that calls no model and counts toward the most rounds; it has no report. A **closed** session is `UnsupportedOperationError`.
- It is reported as a `round` event whose session object carries the whole config from then on, not the patch. The parent's model edits through `subagent_edit`; the person through this member.
