---
sidebarTitle: "Contracts: service and operation"
---

# API contracts: the service and its operation

The chat API schemas, the AG-UI binding, the endpoints' wire, the sign-up gate, limits and configuration. The icons of the Status column are the legend under [Status icons](README.md#status-icons) in the [API index](README.md).

::: in-depth Every contract page: what it is, and its status

| Page | What it is | Status |
|---|---|---|
| [`extensions.md`](extensions.md) | **Start here for the extensions:** every A2A extension this system defines in one table (URI, status, who defines and who uses it, what it is for), how they all work, and what a new page holds | Index of the pages below; the status of each is its own |
| [`chat.cstack`](../../orchestrator/schema/chat.cstack), [`public.cstack`](../../orchestrator/schema/public.cstack) | The chat API as CrateStack schemas ([ADR 0125](../architecture/09-architecture-decisions.md)): 84 procedures, and the Rust client `orch-sdk` generated from them. They replace the OpenAPI document | 🧪 experimental · Built (0.18) |
| [`agui.md`](agui.md) | The AG-UI 1.0 binding: run, connect and capabilities, the log-to-AG-UI mapping, the `vymalo.*` schemas, A2UI | ✅ built · Built |
| [`api-catalog.md`](api-catalog.md) | The public API catalogue at `/.well-known/api-catalog` (RFC 9727): a Linkset of the APIs, their documentation and their health endpoint, with no sign-in; the headers, the relations, the optional `catalog` section and the rules that keep an operator path out ([ADR 0117](../architecture/09-architecture-decisions.md)) | ✅ built · Built 2026-12-01; the edge does not route it yet |
| [`webhooks.md`](webhooks.md) | CI results by webhook: the generic signed shape and the GitHub adapter | 🧪 experimental · Built |
| [`wire-v1.md`](wire-v1.md) | The wire of every endpoint: the standard form for third-party clients, the compact signed wire and CBOR for first-party clients, files as keys, the limits of large bodies, and what A2A and MCP allow ([ADR 0130](../architecture/09-architecture-decisions.md)); [part 2](wire-v1/2-processes-and-limits.md) holds the processes | 🚧 planned · Design accepted 2026-12-07; **nothing is built** |
| [`signup.md`](signup.md) | The sign-up gate: invite-only access, off unless `signup` is configured. The four procedures (`createInvitation`, `listInvitations`, `revokeInvitation`, `redeemInvitation`), the token and how it is kept, the refusals `signup_closed` and `invitation_invalid`, who passes the gate, and what it does not stop | ✅ built · Proposed by an agent, to be confirmed by the owner (issue #295) |
| [`limits.md`](limits.md) | The limits: rules over runs at once, messages and tokens, by role, group or person, with named profiles an operator assigns; off unless `limits` is configured. The most specific rule wins; the refusals and the procedures | ✅ built · Proposed by an agent, to be confirmed by the owner (issue #282) |
| [`signup-hook.md`](signup-hook.md) | The sign-up verification hook: an operator's signed HTTPS endpoint that allows or denies a new person, off unless `signup.hook` is configured. The keys, the signed request, the answer, the refusals `signup_denied` and `signup_hook_unavailable`, and what the hook must check | ✅ built · Proposed by an agent, to be confirmed by the owner (issue #295) |
| [`kill-switch.md`](kill-switch.md) | The kill switch: an operator stops one person from starting new work, off unless `killSwitch` is configured. The three procedures, the refusal `person_blocked`, the record, and who is never stopped | ✅ built · Proposed by an agent, to be confirmed by the owner (issue #295) |
| [`answer-reports.md`](answer-reports.md) | Answer reports: a person reports a bad answer, and the question and answer text are kept 90 days for the support staff. The procedure `reportAnswer`, its refusals and what is kept | ✅ built · the orchestrator's side, 2026-12-14; the app's sheet and the staff console's page are not |
| [`client-version.md`](client-version.md) | The minimum application version: the request header `X-Client-Version`, the setting `server.minClientVersion` and the problem `client_update_required` (426) an older application gets | **Built**; off by default |
| [`config.md`](config.md) | The orchestrator's one YAML configuration file: every key, which environment variable it replaces, which PR builds it; secrets by reference; `GET /api/config`, the web's public subset ([ADR 0034](../architecture/09-architecture-decisions.md), [ADR 0035](../architecture/09-architecture-decisions.md)) | Built (plan 10, S9, 2026-10-02): the file, the loader, `--print-config`, [`config.schema.json`](config.schema.json); `GET /api/config` with S18 |
| [`examples/`](examples/README.md) | Golden event transcripts and AG-UI streams that tests pin | Built |

:::
