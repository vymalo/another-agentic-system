# The orchestrator's configuration file: sharing (14 of 14)

[All parts](../sharing.md)

**A price is a decimal string**: digits, then optionally a point and one to six more digits, at most `1000000` (1 000 000 currency
units per million tokens or per hour); no sign, exponent, space, separator or leading `+`. It is read exactly into millionths of the
currency unit with no floating point anywhere, so a price written as a YAML **number** (`input: 0.40`) is refused as a type error
("expected string"), because a float cannot hold `0.1`; quote it. More than six decimals is refused, not rounded. `"0"` is a price (a
model that costs nothing says so); a model or a sandbox with **no** entry is *unpriced*, which is not the same, and the answer says it
(`"price": null`, `"complete": false`).

The refusals name the key path (`usage.prices.models[1].cachedInput`) and say what a price looks like; none quotes the value. How a
line is priced (one division per line, rounded half up, and what makes a line unpriced) is in
[`chat.cstack`](../../../../orchestrator/schema/chat.cstack) `GET /api/me/usage` and ADR 0065.
