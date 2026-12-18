# The wire: what the orchestrator sends

| Call | Today | Target |
|---|---|---|
| An agent of ours, `wire: compact` | compact signed wire, inner CrateStack CBOR; parts and file references as on `wire: a2a` | the same, small files as byte strings |
| An agent of ours, `wire: a2a` (the chart's `coder`, `chat`, `browser`) | A2A JSON-RPC and SSE, bearer | `wire: compact` once the image serves the signed binding and parts |
| An agent not ours | A2A JSON-RPC and SSE | unchanged |
| A utility model call (titles, descriptions) | compact wire around a JSON Responses body; JSON answer | inner type CBOR, `Accept` CBOR, once the model endpoint takes it |
| The Platform API, from the provisioner | JSON both ways | compact wire with the orchestrator's leaf; `Accept: application/cbor` |
| The credential broker, from the run client | JSON | plain CBOR or compact |
| Agent cards, registry, key sets, OpenID Connect | JSON discovery | unchanged |
| A person's MCP servers, OpenBao, object storage, the dac-plane provider | their own protocol | unchanged |

## The web and the desktop application

The web sends every procedure call as JSON and reads streams as CBOR. The target has two steps.

1. **Plain CBOR now.** The web encodes calls with the CBOR codec it already reads streams with, and asks for CBOR answers. The DPoP proof is unchanged: it covers the method and URL, never the body.
2. **The compact signed wire later**, once the web holds a device key in the browser. The desktop app runs the web's build and follows the same steps.
