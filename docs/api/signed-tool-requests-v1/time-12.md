# Signed requests to a tool server (v1): Time, part 12

Part 12 of [Signed requests to a tool server (v1): Time](time.md).

To check a receiving side: pin the public key above, set the time to a second in `[1790000000 - 30, 1790000030 + 30]`, give the audience
`https://tools.example/mcp`, and the request above. Every check passes and the owner is `amina@example.com`. Each of these must fail, and
fails in the check named: `PUT` or `/mcp2` or one more space in the body (5); `aud` `https://other.example/mcp` (3); a time of
`1790000100` (4); the same header a second time (6); one changed character anywhere in the header (2, or 1 for a character outside the alphabet).

Next: [Security notes](time-13.md).
