# The API: CrateStack RPC, continued

Part of [The API: CrateStack RPC](the-api-cratestack-rpc.md).

- **Calls** (`src/lib/api/rpc.ts`, `client.ts`): `api.getThread({ threadId })` answers `{ data, error, response }`, as the hooks
  have always read it. A refusal is an `ApiProblem` (`status`, the old `code`, `detail`); a success is always 200. What the RPC error does not carry is gone. That is the members of the old problem other than `code` (`at`, `offset`, `question`, `rule`, `limit`, ...). It is also the headers of a handler's answer (`Retry-After`, `Location`, `ETag`). CrateStack writes an absent optional as
  `null`; the app reads it as absent (`absent()`), except the few members whose `null` is an answer (`NULLABLE_MEMBERS`).

More: [continued](the-api-cratestack-rpc-3.md).
