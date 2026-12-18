# Locale: the log and the send

Part of [the locale extension (v1)](../locale-v1.md).

**The log records it, and nothing else does.** The `user_message` carries `locale`, omitted when the message names none. An export shows what the agent was told, and a replay sends the same message.

**The projection adds nothing.** There is no `vymalo.locale` on a frame, no activity and no badge. This is the one place the extension does not copy the tier. The tier is shown in the interface. A locale need not be. It is recorded because the log is the state, and a hint that changes the agent's words must be replayable.

Everything that continues a message continues its hint. A redelivery carries it. A fork's first message and an edit carry their own, or the replaced one's. A message that names none carries none.

**At the send**, the dispatcher puts the row's tag on the request. The adapter reads the card again for that call. A card that lists the extension gets the tag. A card that does not list it, or lists it badly, gets the plain message.

The dispatcher does not fail the job for a locale, and the adapter never refuses a message over one.
