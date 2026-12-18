# Signed requests: the body digest

Part of [the payload](payload.md).

`body_sha256` is `hex(SHA-256(body))`, where `body` is the HTTP message body exactly as sent on the wire:

- For the MCP `POST`, the JSON-RPC message the relay serialised once before sending: it signs the very buffer it sends, never a value serialised again. No `Content-Encoding` is used, so a request that has one is refused.
- For a `GET` or `DELETE`, the body is empty and the digest is that of zero bytes: `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`.

A receiver hashes the bytes it received, before parsing them as JSON, and compares the digests in constant time. A receiver that parses first and hashes a re-serialisation fails on every request whose spacing it changed.
