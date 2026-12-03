# orch-surface-mcp

The MCP server surface. An MCP client (Claude Code, opencode, any client that speaks
[streamable HTTP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)) gives the
orchestrator a job and follows it with six tools at `/mcp`: `list_agents`, `start_job`, `get_job`, `wait_for_job`,
`answer` and `cancel_job`, and serves the caller's prompt library as MCP prompts (`prompts/list`, `prompts/get`). The
decision, with its diagrams, is
[ADR 0019](../../../docs/architecture/09-architecture-decisions.md).

`answer` takes the person's `Prompt-User-Signature` header when the request carries one, checks it as the AG-UI
run does (`p` over `thread` = the job id, `agent` = the thread's agent, `msg` = the id of the interrupt the thread is blocked on (`int-<seq>`, found by replaying the thread's events through the AG-UI projector, as a resume signs it; the empty string when the thread is not blocked), `content` = `text` as
a JSON string, no `forwardedProps`) and forwards the envelope with its binding; an envelope that is not the call's is
dropped, and a call with none sends the agent none. The crate depends on `orch-agui-projection` for that replay. `tests/tools.rs` holds it. A static token names no client, so
nothing is refused.

## Where it sits

An adapter over [`orch-app`](../app/README.md)'s `App`, like every inbound surface
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). It depends on `App`,
[`orch-core`](../core/README.md), `orch-ports` (the `Ports` bound) and [`orch-api`](../api/README.md) (the shared
`SurfaceRoutes` and problems), and on [`rmcp`](https://crates.io/crates/rmcp) 3.5 for the protocol. It calls `App`
directly (`create_thread_as`, `submit`, `cancel`, `get_thread`, `list_events`, `event_stream`), **not** through the inbox: the caller
is authenticated and waits for the answer. It is a Cargo feature of the binary ([`orchestrator`](../../bin/orchestrator/README.md),
feature `surface-mcp`, on by default) and is mounted by `ORCH_SURFACES` (name `mcp`).

## Features and environment

No Cargo features. The crate reads no environment: the binary reads these and builds an `McpConfig` from them.

| Variable | Meaning |
|---|---|
| `ORCH_SURFACES` | include `mcp` to mount this crate |
| `MCP_TOKENS_FILE` | YAML list of `{user, tokenEnv}`; required with `mcp` on a role that serves HTTP. The binary checks `user` against the deployment's `auth.jwt.userClaim`: an e-mail address (`email`, or a mode that reads a header), the identity provider's `sub` (`sub`, ADR 0108, ANR-1163), or what the claim yields (any other, ANR-1186). The token's principal has an `email` only when its user is an e-mail address (an `@`), `None` otherwise |
| `MCP_TOKEN_<NAME>` | whatever `tokenEnv` names; the bearer token, secret, at least 32 bytes; unset, empty or shorter is a startup error |
| `MCP_ALLOWED_HOSTS` | the `Host` values accepted, comma separated, each `host` or `host:port` (a URL or `*` is a startup error); required with `mcp` |
| `MCP_ALLOWED_ORIGINS` | browser origins let through (`https://app.example.com`, comma separated); default none |
| `ORCH_PUBLIC_URL` | the chat's public origin; without it `start_job` has no `web_url` |
| `MCP_WAIT_MAX_SECS` | the largest `timeout_secs` of `wait_for_job`; 1 to 86400, default 3600 |
| `MCP_WAIT_MAX_CONCURRENT`, `MCP_WAIT_MAX_PER_USER` | open waits per process (default 256) and per user (16); at least 1 |

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests
