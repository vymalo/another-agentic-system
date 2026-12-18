# A2A extension: model relay (v1): Conformance, part 3

Part 3 of [A2A extension: model relay (v1): Conformance](conformance.md).

- `dev/kagent-e2e.sh` passes unchanged.

## Verified and unverified (2026-10-11)

*Verified 2026-10-11 in this repository:* the named endpoints and their `baseUrl` (up to and not including `/chat/completions`), key and timeout ([`config.md`](../config.md), `orchestrator/crates/model-openai/README.md`); the thread token
and endpoint rules this page reuses ([`thread-tools-v1.md`](../thread-tools-v1.md)); the `model_usage` event ([ADR 0056](../../architecture/09-architecture-decisions.md)).

*Unverified:* the names of the usage members, the usage-bearing last chunk of `stream_options.include_usage` and the exact error envelope of OpenAI's API (its reference answered HTTP 403 to the fetch tool on 2026-10-11,
so nothing was re-read); that the gateways ADR 0005 names (EAIG, AISIX) pass `stream_options` and report usage the same way; the provider-specific names of the reasoning fields; and the adam-rs client side, which is
that repository's.
