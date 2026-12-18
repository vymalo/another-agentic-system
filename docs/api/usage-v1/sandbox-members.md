# Usage: the members of `sandbox`

Part of [usage (v1)](../usage-v1.md).

| Member | Required | Meaning |
|---|---|---|
| `environment` | yes | `kubernetes`, `local` or `devcontainer`, exactly. The list is closed. Another word makes the member invalid, and a new environment is a change to this page. |
| `usage` | no | The entries, at most 8. Absent: not measured. |
| `usage[].cpuMillis` | no | The CPU the sandbox reserved, in millicores: the run container's request, not its limit. Absent when the pod had neither a request nor a limit. That is not zero. |
| `usage[].memoryBytes` | no | The memory reserved, in bytes. The same absence. |
| `usage[].commands` | yes | How many commands ran in a sandbox of this shape. |
| `usage[].milliseconds` | yes | The sum of those commands' wall times, in whole milliseconds. |

**Every count is an integer from 0 to 9007199254740991**, a JSON number with no fractional part. `81234.0` is valid, as for token counts in section 3.

## Invalid

A `sandbox` is invalid when:

Continues in [part 2](sandbox-members-2.md).
