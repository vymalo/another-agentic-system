# Questions (`questions/v1`)

The card lists the extension. The adapter reads a set with `QuestionsAskedData::from_value`, as for an A2A agent; a `get_task` snapshot holds it.

- The answer is the one data part of the answer's media type in a message with a `task_id`. It goes to `Engine::answer_questions_with_files`, with the message's files as file parts.
- The engine's refusal becomes `AgentError::AnswerRefused` with its closed code: `Rejected` for `not_pending`, `Invalid` otherwise. Nothing is delivered and the run keeps waiting. "Not now" resumes it.
- The adapter refuses an answer with other data parts, no task or a model pick. The answer has no prompt statement: the run keeps its first message's.
