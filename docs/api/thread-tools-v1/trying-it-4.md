# A2A extension: thread tools (v1): Trying it, part 4

Part 4 of [A2A extension: thread tools (v1): Trying it](trying-it.md).

**Lifetime.** `THREAD_TOOLS_TOKEN_TTL_SECS`, default **7200** (two hours), allowed 60 to 86,400. Two hours because a
task can run long, and an ask can last half an hour inside it; a call that fails with 401 in the middle of a task is
hard for an agent to recover from. The token's protection is its **scope** (one thread, one caller) more than its
brevity.

**Minting.** By the A2A adapter, when it sends the message, from a non-secret grant on the send request. The key comes
from the configuration, so **any replica can verify** a token any replica minted (the processes stay stateless,
[ADR 0001](../../architecture/09-architecture-decisions.md)). The key is at least 32 bytes. For an asked agent the token
is not optional: an ask to a card that lists the extension is sent with it or not at all ([The message](the-message.md#the-message)).

**Rotation.** `THREAD_TOOLS_SECRET_PREVIOUS` is verified, never used to sign. The header's `kid` says which key to try
(the current or the previous one). Rotate by moving the current key to `…_PREVIOUS` and setting a new one; remove the
previous key once the longest lifetime in use has passed.

Next: [Verification](trying-it-5.md).
