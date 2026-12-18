# AG-UI projection

Back to [Orchestrator crates](../05-orchestrator-crates.md).

| Crate | What it is |
|---|---|
| `orch-agui-proto` | AG-UI 1.0 wire types as closed serde enums, checked against the official JSON Schema. |
| `orch-agui-projection` | The pure fold from events to AG-UI frames, and a `RunAgentInput` to core inputs. |

The binary, `orchestrator` in `bin/`, is in [surfaces](surfaces.md).
