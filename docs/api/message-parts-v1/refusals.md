# Message parts: refusals

Part of [Message parts (v1)](../message-parts-v1.md).

## Refusals

Each comes before the stream. Nothing is written.

| Status | Code | When |
|---|---|---|
| 400 | none | `vymalo.parts` is not an array of the shapes above, holds more than 16, or a part breaks a limit (a data part that is not an object, too large or of another type; too many or too large files; a file named twice). |
| 400 | none | The run also makes a fork (`vymalo.fork`): a fork's first message holds words only. Send the parts in the message after it. |
| 422 | `parts_unavailable` | `chat.parts` is `false`. |
| 422 | none | A file is not one of the person's for this thread. The answer is the same for another person's file, another thread's and a missing one. |
| 422 | none | The live card of the agent does not take a part (no `file-refs/v1`, or a type its input modes do not list; a card with no input modes is not judged here). The answer names no file or type. It is the rule the send applies, so the refusal comes now, not after the turn. |
| 422 | none | The message stops the run before it: it holds words only, so its parts would be lost. Send them once that run has ended. |

A retry of a message the log already holds attaches to it; its parts are the log's, and the retry's are not read again. Only the thread's own person can name a file, and the check runs again when the message is written, with the limits, so no surface can skip it.
