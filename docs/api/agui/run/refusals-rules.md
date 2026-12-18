# Run refusals: 422

A 422 is written before the stream; nothing was written to the log.

- A `vymalo.fork` whose `after` is not an event of the parent.
- A `vymalo.mentions` reference that does not hold against the text, the registry or the caller's roles ([mentions](../props/mentions.md)).
- Nothing to run: no new message, no answer, and a `runId` the thread does not hold. A resent message the log holds attaches to the run it opened, whatever `runId` it carries (ADR 0082).
- `code: message_id_reused`: a message id the log holds, sent with other words. An id is bound to its text, so an edited message needs a new id.
- More than one new message; a new message that is not from the user; a message without text.
- A `resume` payload with no `text`; a `resume` answer together with a new message; a reused `runId`.
- An A2UI action is refused when it is malformed or names a surface the thread does not have. It is refused when it names one whose operations are not `"1.0"`. It is refused when it comes with a message, an answer or a cancel ([actions](../a2ui/actions.md)).
- A `vymalo.tools` that names a server the deployment does not offer for the agent, or more than 16 (ADR 0024).
- `code: child_thread`: a fork from a child session's thread, or a run on a child's own thread (ADR 0072).
