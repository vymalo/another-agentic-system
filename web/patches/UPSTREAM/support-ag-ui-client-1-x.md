# Support `@ag-ui/client` 1.x

Part of [Upstream twins of the patches](../UPSTREAM.md).

Not a patch: `web/pnpm-workspace.yaml` overrides `@ag-ui/client` to `1.0.0`, and the web depends on it
directly (spike S5, [`../README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#spike-s5-the-runtime-on-agui-client-100)).

**Title:** Support `@ag-ui/client` `^1.0.0`

**Problem.** `@assistant-ui/react-ag-ui@0.0.62` depends on `@ag-ui/client` `^0.0.59`, a week after
AG-UI 1.0 and `@ag-ui/client@1.0.0` shipped (2026-09-17). An application on 1.x ends up with two
copies of the client, or overrides the range.

**Finding.** The runtime imports one value from `@ag-ui/client` (`buildResumeArray`, in
`tool-approval`) and otherwise only types (`AbstractAgent`, `AgentSubscriber`, `RunAgentParameters`,
`RunAgentResult`); both exist in 1.0.0 with the same shape. With the override, the runtime drives
`AbstractAgent.runAgent`/`connectAgent` of 1.0.0 and passes our goldens, the one gap being the
`cancelled` outcome above (1.0 is where it appears).

**Proposed change.** Widen the dependency to `^1.0.0` (or accept both majors), and land the
`cancelled` outcome with it.

