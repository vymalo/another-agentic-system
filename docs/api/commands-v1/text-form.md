# Commands: the text form

Part of [A2A extension: commands (v1)](../commands-v1.md). Any message, activated or not.

## 3. The invocation

| The text | The agent reads |
|---|---|
| `/review acme/widgets` | `review` with the arguments `acme/widgets` (the rest, trimmed). |
| `/review` | `review`, no arguments. |
| `/review\nacme/widgets` | The same as the first line: the name ends at whitespace. |
| `/tmp is full` | Plain text: `tmp` is not served, so nothing is invoked. |
| `//review` | The literal `/review`: one slash is dropped, nothing is expanded. How a person writes a name without invoking it. |
| `please /review it` | Plain text: a name is read only at the **start**. |

A `/word` that is not served reaches the agent as written. `//word` is the literal escape only for a **served** name.

**A message that carries a form's answer is never a command.** An A2UI `action` part is a click on a form: its text is not read as `/name`, and a metadata command beside it is `invalid params`. A value typed into a form can never become an invocation by accident.
