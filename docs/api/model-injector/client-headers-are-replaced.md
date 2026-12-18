# A client's own headers are replaced

Part of [the model-credential injector](../model-injector.md).

Envoy Gateway applies the `ok_response` headers to the upstream request. Each one replaces a header of the same name that the client sent, so exactly one of each reaches the model endpoint.

The spike sends its own `Authorization` and `x-account-id`, then reads WireMock's request journal. The journal holds one `Authorization` (the leased one) and one `x-account-id` (the lease's account), never the client's values.

A client's own `x-budget-remaining` does not help either: the gateway still answers `402`.

Run it with `cargo xtask cluster spike`.
