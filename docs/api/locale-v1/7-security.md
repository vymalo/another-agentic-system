# Locale: 7. Security

Part of [the locale extension (v1)](../locale-v1.md).

- **A hint is not a boundary or a promise.** The agent may ignore it. The orchestrator cannot see inside a task and does not try.
- **It never grants anything.** A locale changes no tool, credential, tier, scope or audience. An agent that reads it as a permission has a defect.
- **The tag is untrusted input.** It is validated (length bound, ASCII only, the grammar) and refused rather than passed through. It never builds a path, a key or a query. It travels in one metadata member and one header.
- **The log holds the tag and only the tag.** It is a bounded BCP 47 tag, never a free string. It is not a title, a description or a search word, because the search index folds the message text, not its members.

## The agent's words never fill a high-risk string

This is a client rule, not a prompt. A model that writes German barely must not produce the text of a consent screen, a button that spends money, or a payment.

- A [trusted component](../trusted-components-v1.md)'s label and fields are the client's own reviewed strings per language. The agent names the component, never its words.
- Payments, consent and legal text are the client's static strings, translated by people, whatever language the hint names.
- Everything the agent writes is drawn as the person's text (sanitized Markdown), never as interface chrome.
