# AG-UI binding: The agent's checks artifact (2 of 14)

[All parts](../the-agent-s-checks-artifact.md)

| The report | The `agent_checks` result |
|---|---|
| `passed: true` | passed, as before |
| `passed: false`, every finding marked `preexisting: true`, or the report itself marked `preexisting: true` | **passed**, with a `summary` that says which: `<the agent's summary> - failing on the base commit <12 hex> too, so not caused by this work: `yarn check`, ...`; no findings, no rework |
| `passed: false`, some findings marked and some not | failed; the findings are the unmarked ones, then one that names the marked ones as failing on the base too (`leave those`) |
| `passed: false`, nothing marked, or a finding with `preexisting` of another type (`"true"`, `1`) | failed, as before: an agent that says nothing about the base is held to its checks |

A report from an agent that does not know the field (no `preexisting` anywhere) is read exactly as before. More than 20
marked findings are counted ("and N more"), not listed. The mark is the agent's word: like the rest of the agent's checks it is
the agent vouching for itself (the verifier and CI, when required, look at the commit independently). The checks of an
agent that pushed nothing are not read at all: a job with no pushed commit is an answer.
