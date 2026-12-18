# Questions: in-process status and open points

Part of [questions (v1)](../questions-v1.md).

**Status.** Items 1 and 2 are built on adam-rs v0.25.0, whose `adam-engine` gives a host the set and takes a typed answer. Item 3, the explore helper, is not built yet.

- `EngineAgentClient` lists `questions/v1` on its card.
- It reads the set of a waiting run (`RunInfo::questions`) as the A2A mapping does. It sends one `questions_asked` update per `askId`, before the `input_required` status.
- A set that breaks a rule is dropped. The words stay as one text question.
- The answer reaches the run through `Engine::answer_questions_with_files`, with the files it names. No A2A part is used.
- The engine checks the answer again with the same crate. It refuses with the same closed code, in `AgentError::AnswerRefused`, and the run keeps waiting.
- Not now resumes the run.
- The adapter refuses an answer that carries other data, names no task or carries a model pick.

## Open points

- **A spike while the thread waits.** A new user message on a waiting thread is the answer ([inbound table](../agui/inbound-ag-ui-core-input-continued.md)). Not checked: that a child-session `start` sent then is not taken as the answer. [Section 8](8-the-orchestrator.md) requires it, and the orchestrator's slice proves it with a test first.
- **Files an agent made.** An attachment names a file id of the thread. Not checked: whether the files an agent stores get ids in the same space as a person's uploads. Until then, an agent attaches only files that have an id.
