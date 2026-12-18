# Signed requests: on cratestack

Part of [what a tool server must check](checks.md).

Unverified against the server it is for (vaam-apps' endpoint is not built); verified 2026-11-02 for the library calls, which the tests of `orch-signed-request` make.

A cratestack 0.17 MCP endpoint does check 2 with `StaticVerifierResolver` (one entry per pinned key) and `open_claims`, in an `AuthProvider`. It declares the header with `CredentialPresence::ask_provider()` and `Credential::header(headers, "tool-request-claims")` in `AuthProvider::credential`, so a request without the header gets the 401 challenge before its body is read. The guard then calls `authenticate` with `RequestContext { method, path, query, body, .. }`, the canonical request: `body` is the exact bytes received, `path` the resource's path, `query` must be `None`. Checks 3 to 7 are the provider's. `with_credential_headers([HeaderName::from_static("tool-request-claims")])` keeps the value out of the logs and out of rmcp.
