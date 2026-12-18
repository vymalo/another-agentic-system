# Thread tools: token lifetime, minting and rotation

Part of [the token](token.md).

**Lifetime:** `THREAD_TOOLS_TOKEN_TTL_SECS`, default **7200**, allowed 60 to 86,400. A task can run long and an ask can last half an hour inside it, and a 401 mid-task is hard for an agent to recover from. The protection is the scope (one thread, one caller) more than brevity.

**Minting:** by the A2A adapter when it sends, from a non-secret grant on the send request. The key comes from configuration, so any replica verifies a token any replica minted ([ADR 0001](../../architecture/09-architecture-decisions.md)). The key is at least 32 bytes. For an asked agent the token is not optional: an ask to a card that lists the extension is sent with it or not at all ([the message](the-message.md)).

**Rotation:** `THREAD_TOOLS_SECRET_PREVIOUS` verifies and never signs; `kid` says which key to try. Move the current key to `…_PREVIOUS`, set a new one, and remove the previous once the longest lifetime in use has passed.
