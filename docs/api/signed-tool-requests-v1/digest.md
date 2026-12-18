# Signed tool requests (v1): the body digest

Part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md); the payload is on [its page](payload.md).

`body_sha256` is `hex(SHA-256(body))` over **the bytes as sent on the wire**.

- For the MCP `POST`, that is the JSON-RPC message serialised once; the relay signs the very buffer it sends. No `Content-Encoding` is used: refuse a request that has one.
- For `GET` and `DELETE` the body is empty: `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`.

A receiver hashes **the bytes it received**, before parsing, and compares in constant time. One that parses first and hashes a re-serialisation fails on every request whose spacing it changed.
