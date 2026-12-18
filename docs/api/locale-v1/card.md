# Locale: the card and activation

Part of [A2A extension: locale (v1)](../locale-v1.md).

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/locale/v1",
 "required": false,
 "params": {"locale": "en-GB"}}
```

`locale` is optional: the tag the agent writes in when a message names none (BCP 47), or absent. `required` stays `false`.

The card is read on every send, never cached, and fails closed. The extension is used when the URI matches exactly and a `locale` in `params` is a tag. A card with a `locale` that is not a tag offers nothing: the message goes plain, because a hint that cannot be delivered is dropped, never guessed at. The AG-UI capabilities gain no key for it: the tag comes from the client's own state.

## 2. Activation

The URI goes in the `A2A-Extensions` header and in `message.extensions` only when the run named a locale **and** the live card lists the URI with well-formed `params`.

A message with no locale does not activate the extension and carries no member, never an empty string. An agent must not read a locale from a message that did not activate it.
