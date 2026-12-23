# Locale: conformance

Part of [the locale extension (v1)](../locale-v1.md).

`cargo xtask dev e2e locale` plays the client, and a WireMock agent plays the agent side. A build is tested for:

- A card that does not list the URI gets no header, no `message.extensions` and no metadata. The request is the plain one, with or without a locale.
- A message that names no locale activates nothing and carries no member, even on an agent that lists it.
- A card that lists the URI with a `locale` that is not a tag offers nothing, and the message is sent plain.
- A tag that is not BCP 47 is **400** and nothing is written. A tag is accepted whatever the case of its subtags.
- The tag reaches the agent in the metadata under the URI, with the URI in the header and in `message.extensions`.
- The log records it once, on the `user_message`. An export holds it there only. The AG-UI stream has no `vymalo.locale` and no activity for it.
- A redelivery carries the recorded tag, a fork's first message the one its request names, and an edit that names none the replaced message's.

What was [checked, and what was not](checked-against.md).
