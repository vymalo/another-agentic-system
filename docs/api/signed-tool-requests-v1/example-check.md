# Signed requests: checking a receiver

Part of [the worked example](example.md).

To check a receiving side: pin the public key, set the time to a second in `[1790000000 - 30, 1790000030 + 30]`, give the audience and the request above. Every check passes and the owner is `amina@example.com`. Each of these fails in the check named: `PUT`, `/mcp2` or one more space in the body (5). `aud` `https://other.example/mcp` (3); a time of `1790000100` (4). The same header a second time (6); one changed character anywhere in the header (2, or 1 for a character outside the alphabet).
