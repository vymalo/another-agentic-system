# Signed requests to a tool server (v1): Time, part 9

Part 9 of [Signed requests to a tool server (v1): Time](time.md).

| | |
|---|---|
| Private seed (32 bytes) | `7468726f77617761792d656432353531392d736565642d646f2d6e6f742d7573` (the ASCII text `throwaway-ed25519-seed-do-not-us`) |
| Public key | `0b9dad9357600169c616911b2894775ce6b806321242ecc7b55ead663ede4e63` |
| `kid` | `34b84aeaf4b08543` |
| Audience | `https://tools.example/mcp` |
| `iat`, `exp` | `1790000000`, `1790000030` |
| `cti` | `0102030405060708090a0b0c0d0e0f10` |

The request, a `tools/list` of the MCP endpoint at `https://tools.example/mcp`, for the thread `0194a6c2-6b1e-7c3a-9f40-5d2e8b7a1c33`,
owned by `amina@example.com`:

```text
POST /mcp HTTP/1.1
Host: tools.example
Content-Type: application/json
Tool-Request-Claims: <the value below>

{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}
```

The body is 58 bytes; `body_sha256` is `17b0e4fe8898d0f7b668dd1437d3078266e8d170bc490ebbb012e2bbbcd7b913`. The payload (188 bytes):

```json
{"method":"POST","path":"/mcp","body_sha256":"17b0e4fe8898d0f7b668dd1437d3078266e8d170bc490ebbb012e2bbbcd7b913","thread":"0194a6c2-6b1e-7c3a-9f40-5d2e8b7a1c33","owner":"amina@example.com"}
```

The `COSE_Sign1`, 379 bytes, taken apart:

Next: [part 10](time-10.md).
