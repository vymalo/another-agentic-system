# Suggestions, continued

Part of [Suggestions](suggestions.md).

- **Under the last answer**, the chips of the newest job that has them (`suggestion-chips.tsx`). A tap **fills the message box**
  with the suggestion's text and focuses it; it **never sends** and starts no run ([ADR 0013](../../docs/architecture/09-architecture-decisions.md),
  rule 7). The card of an older job is not drawn: a suggestion belongs to the job whose final answer it follows.
- **Nothing else.** There is no `thread.suggestions` member of the snapshot and no field of the thread resource; the export
  holds the `thread_suggested` event with every other event, and a fork inherits none of its parent's suggestions (its own jobs
  ask again). The mock's `suggest` script writes the `suggestions` golden, and `mock/golden.test.ts` compares it.
- **Parsing.** `parseSuggestions` in `lib/agui/vymalo.ts` needs a `job` >= 1 and at least one suggestion of 1 to 80
  characters; it drops what the contract does not allow (a non-string, an empty one, a longer one) and draws the rest as text.

