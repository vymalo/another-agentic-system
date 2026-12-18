# A signed message and a stop

A prompt signature covers one message, so it is never joined to another (ADR 0087, amended). While a stop holds a message, a further message is **409** `code: stop_pending` when the held message or the new one is signed. This holds for either kind (`steer` or `interrupt`). It comes before the stream, with nothing written.

The consumer sends it again, signed anew if it must be, once the held message is no longer waiting. Two unsigned messages are joined as before. A retry of the request that is held is not refused: it attaches, as any retry does.

The signature itself: [the header](../props/signature.md) and [its checks](../props/signature-check.md).
