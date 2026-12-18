# Locale: 6. The orchestrator

Part of [the locale extension (v1)](../locale-v1.md).

The client sends the tag on the run that carries the message: `forwardedProps["vymalo.locale"] = "fr-FR"`. `null` or no member means no hint, and nothing is activated.

The orchestrator makes one check before it writes anything. The member must be a string that is a BCP 47 tag. Otherwise the answer is **400** "vymalo.locale must be a BCP 47 language tag, for example en-GB".

There is no cap, no role and no card read at this point. A hint is never a reason to refuse a message. The card is read at the send, as for every other extension.

Which message carries which locale is in [the table](which-message.md). What the log keeps is in [the log and the send](log-and-send.md).
