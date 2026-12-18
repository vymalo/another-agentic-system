# Questions: 10. The agent's tool

Part of [questions (v1)](../questions-v1.md).

## 10. The agent's tool

An adam-rs agent's model asks through one tool, `questions`, with the arguments `{title?, intro?, questions[]}`. That is the set of section 3 without `v` and `askId`, which the agent adds. The tool checks the set with `adam-questions` and returns a check's error to the model to fix, before anything pauses. It replaces adam's older ask tool, its `Choices` form and its plain-text fallback, in one hard cutover.

In-process agents are [section 11](11-in-process-agents.md).
