# Prompt library (v1): text a person reads

Part of [A person's prompt library (v1)](../prompts-v1.md); the fields are on [their page](fields.md).

**Text a person reads** (a title, a description, a variable's texts) also refuses two sets, with the control-character error. They are the **bidirectional embeddings, overrides and isolates (U+202A to U+202E, U+2066 to U+2069)** and the **line and paragraph separators (U+2028, U+2029)**. A shared title that reorders what follows can pass for another person's. Zero-width joiners, left-to-right and right-to-left marks and the rest stay allowed. The body is judged by its own row. **A client draws these fields as plain text.**

The **id** is made by the server: `p-` and 12 characters of `[a-z0-9]`. It is global, so a person in the audience fetches a shared prompt without knowing its author. A path id of another form is `400 bad_request`.
