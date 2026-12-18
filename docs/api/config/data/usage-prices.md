# usage: how a price is written

**A price is a decimal string**: digits, then optionally a point and one to six more digits. The most is `1000000`, a million currency units per million tokens or per hour. No sign, exponent, space, separator or leading `+`. It is read exactly into millionths with no floating point, so a YAML **number** (`input: 0.40`) is refused as a type error ("expected string"): quote it. More than six decimals is refused, not rounded. `"0"` is a price (a model that costs nothing says so). A model or sandbox with **no** entry is *unpriced*, which is different, and the answer says so (`"price": null`, `"complete": false`).

Refusals name the key path (`usage.prices.models[1].cachedInput`), say what a price looks like and never quote the value. How a line is priced (one division per line, rounded half up, and what makes a line unpriced) is in [`chat.cstack`](../../../../orchestrator/schema/chat.cstack) `GET /api/me/usage` and ADR 0065.
