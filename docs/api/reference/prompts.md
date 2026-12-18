# Prompts

[Index](../reference.md).

A person's prompt library.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listPrompts` | query | Lists the prompts in the person's library. | `scope?`: `PromptScope`, `cursor?`: `String` | `PromptList` |
| `createPrompt` | mutation | Saves a new prompt. | `body`: `CreatePromptRequest` | `Prompt` |
| `getPrompt` | query | Reads one prompt. | `promptId`: `String` | `Prompt` |
| `updatePrompt` | mutation | Changes a prompt. | `promptId`: `String`, `body`: `UpdatePromptRequest` | `Prompt` |
| `deletePrompt` | mutation | Deletes a prompt. | `promptId`: `String`, `revision?`: `String` | `NoContent` (`{}`) |
| `renderPrompt` | query | Fills in a prompt's variables and returns its text. It reads: nothing is written. | `promptId`: `String`, `body`: `RenderPromptRequest` | `RenderedPrompt` |
