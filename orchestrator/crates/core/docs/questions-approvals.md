# Questions and tool approvals

## Questions (`questions/v1`)

The set and answer types come from `adam-questions` (adam-rs v0.25.0), which is pure.

- `QuestionsAskedData::from_value` checks a set with that crate, refuses a rule-breaking set whole and drops an `explore` from every option.
- `AgentUpdate::QuestionsAsked` becomes the `questions_asked` event.
- An answer in the parts of a message to a blocked thread becomes `questions_answered` in the same commit. It comes before the `user_message`, which keeps the files and not the answer's data part.
- `without_code` is the set for a client that does not read an option's `code`: each code moves into its question's `description`, within the limit of 2 KiB.
- `AnswerOutcome`: answered, skipped, investigate. `text_set` is the one required `text` question that stands for an `input_required` with no set.

Tool approvals: [`approvals/v1`](approvals.md).
