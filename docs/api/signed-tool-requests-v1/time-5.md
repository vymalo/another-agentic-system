# Signed requests to a tool server (v1): Time: On cratestack

Part 5 of [Signed requests to a tool server (v1): Time](time.md).

### On cratestack

*Unverified against the server it is for* (vaam-apps' endpoint is not built); *verified 2026-11-02* for the library calls, which the
tests of `orch-signed-request` call. A cratestack 0.17 MCP endpoint does 2 with `StaticVerifierResolver` (one entry per pinned key) and
`open_claims`, in an `AuthProvider`; it declares the header with
`CredentialPresence::ask_provider()` and `Credential::header(headers, "tool-request-claims")` in `AuthProvider::credential`, so a
request without the header gets the 401 challenge before its body is read; and the guard then calls `authenticate` with
`RequestContext { method, path, query, body, .. }`, the canonical request: `body` is the exact bytes received, `path` is the
resource's path, `query` must be `None`. Steps 3 to 7 are the provider's. `with_credential_headers([HeaderName::from_static("tool-request-claims")])`
keeps the value out of the logs and out of rmcp.

Next: [Keys and rotation](time-6.md).
