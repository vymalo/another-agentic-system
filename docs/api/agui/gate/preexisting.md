# Pre-existing failures

| The report | The `agent_checks` result |
|---|---|
| `passed: true` | passed |
| `passed: false`, every finding marked `preexisting: true`, or the report itself marked | **passed**, with a `summary` that says which: `<the agent's summary> - failing on the base commit <12 hex> too, so not caused by this work: `yarn check`, ...`. No findings, no rework |
| `passed: false`, some findings marked and some not | failed. The findings are the unmarked ones, then one that names the marked ones as failing on the base too (`leave those`) |
| `passed: false`, nothing marked, or a `preexisting` of another type (`"true"`, `1`) | failed: an agent that says nothing about the base is held to its checks |

- A report from an agent that does not know the field is read as before.
- More than 20 marked findings are counted ("and N more"), not listed.
- The mark is the agent's word: like the rest of its checks, the agent vouching for itself. The verifier and CI, when required, look at the commit independently.
- The checks of an agent that pushed nothing are not read: a job with no pushed commit is an answer.
