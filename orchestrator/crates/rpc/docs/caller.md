# The caller

`ChatAuth` reads the `Principal` the identity layer put in the request's extensions and carries it in the `CratestackContext`. The claim `id` (the schema's `auth Caller`) is what `@allow(auth() != null)` tests. The whole principal is JSON in the extension `orch.principal`. The forwarder puts it back in the request to `internal`, the router in front of the identity layer. A call with no principal is `Unauthorized`. `PublicAuth` is nobody.
