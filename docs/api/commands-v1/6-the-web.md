# Commands: 6. The web

Part of [commands (v1)](../commands-v1.md).

The web draws a `/` menu in the composer only when the selected agent's capabilities document has `custom[<uri>]`.

- It lists the commands in the document's order (sorted by name), each with its description and, when it has one, its `argumentHint` beside the name.
- Picking one inserts text: `/name ` with a trailing space when the command takes arguments, `/name` when it does not. The person may type the arguments, edit the text, or send it as it stands.
- Nothing is sent as metadata today. The inserted text is the message, and the text form invokes the command. A client that sends the metadata form is welcome to, but the web does not.
- An agent that lists no command, or lists it badly, gets no menu, no disabled control and no placeholder.
- The web stores nothing. The list is the live document's.

[Security](7-security.md).
