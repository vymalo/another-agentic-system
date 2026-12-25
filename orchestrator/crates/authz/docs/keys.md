# API keys and cloud agents

**An API key** (ADR 0083) is a `Principal` with `key_scopes`. `Policy::access` cuts its roles to those scopes; `Permission::barred_for_a_key` (`apikey.create`, `account.delete`, `tools.user.add`) is never in the cut. `Access::is_api_key` says it.

**A person's own cloud agent** (ADR 0131): its audience is `AgentAudience::Owner`. `meets_audience` lets in the person whose owner key it names and no one else, an administrator who is not the owner included. `AgentAudience::Shared` (amendment 13) also lets in the members it names, and no administrator. A role's `agents` list is not asked; any role holding `agent.read` or `agent.invoke` is enough.

**Tests** (`cargo test -p orch-authz --locked`): `src/tests.rs` (grants, scopes, audience, shared threads, built-in roles) and a property test of the fail-closed rule. `cargo tree -p orch-authz -e normal` shows two workspace crates and nothing of an I/O stack.
