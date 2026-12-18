# The orchestrator's configuration file: Every key (1 of 15)

[All parts](../every-key.md)

## Every key

**Now** is built (S9; the `artifacts` keys by S10 and S11, the `auth` keys by S14 and S15, the `models`, `tasks` and `ui` keys by S18); **reserved** names the PR and the ADR that bring it. "Replaces" is the environment variable
(and flag) of today; during the transition release it still works and wins over the file, with a warning naming the
variable and the key ([ADR 0034](../../../architecture/09-architecture-decisions.md)). A
secret variable of today stands for a reference to itself (`ORCH_DATABASE_URL` set means `database.url: { env: ORCH_DATABASE_URL }`).
`ORCH_MODEL_API_KEY` and `models.endpoints.<name>.apiKey` were removed (ADR 0123): the orchestrator's own model calls carry the person's
signed prompt and no key, so a configuration that names either is refused at load.
