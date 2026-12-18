# The wire: rules

1. **Two forms on every endpoint that takes a body.** A server MUST accept the standard form and the compact signed wire, unless the endpoint is standards-bound. Plain CBOR is accepted wherever the compact signed wire is.
2. **No JSON from a first-party client.** It MUST send the compact signed wire when it holds a signing key (a device key or a workload leaf), plain CBOR otherwise.
3. **The inner type is CBOR.** A CrateStack procedure reads CrateStack's CBOR with compact keys. A standard body travels as the same data model with text keys.
4. **`Accept` chooses the answer**, never the request's media type. First-party: CBOR, a CBOR sequence or the answer form. Third-party: JSON or SSE, as today.
5. **A refusal follows `Accept`.** First-party gets the problem's members as CBOR, or a stream's error item. Third-party keeps `application/problem+json`. This amends ADR 0102, decision 6, for first-party clients only.
6. **A file in an answer is a key** with its media type, size and hash. A first-party client asks for a presigned URL for the bytes.
7. **Files go in through object storage**: a presigned `PUT`, then the key.
8. **Discovery stays standard**: the agent card, registry, API catalogue and key sets are JSON for everyone.
9. **Enforcement comes last, for first-party credentials only.** Once every first-party client is compact, a server MAY refuse a JSON body sent with a first-party credential: `415 compact_required`. It MUST NOT refuse a third-party client for JSON.
