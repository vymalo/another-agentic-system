# A2A extension: thread tools (v1): secret_collect, part 5

Part 5 of [A2A extension: thread tools (v1): secret_collect](secret-collect.md).

**A second call is a second version.** The tool is not idempotent: calling it again with the same name and key writes
`#v2`, as any other write of a name does, and the versions before it stay readable for 24 hours
(`VaultStore`'s `SUPERSEDED_GRACE`). An agent that is not sure whether its last call landed should read the thread
rather than send the key again.

**Not built here.** The composition root that mounts this tool with a real `KeyProver` (an HTTP adapter that calls each
provider's own read with the key: `GET /v1/models` for an OpenAI-compatible server, `GET /user` for GitHub) is a later
slice: today the port, the refusing `NoKeyProver` and the testkit's fake are what exist, and a deployment that mounts
the tool over `NoKeyProver` refuses every key rather than saving one unproved.
