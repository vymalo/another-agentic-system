# Gate sources this build honours

| Source | In `require` as | This build |
|---|---|---|
| The agent's own checks (its `checks` artifact) | `agent-checks` | **Honoured** |
| CI on the pushed commit | `ci` | **Honoured**: a signed report about the pushed commit ([`webhooks.md`](../../webhooks.md)) is the verdict. `ci.required` and `ci.timeoutSecs` are for a deployment or an `AGENTS_FILE` entry, never per thread (a request that sets them is 400). A gate that requires `ci` names the checks that count (`ci.required`, `ORCH_CI_REQUIRED` for the deployment): adding `ci` on a policy with no names is 400 ("no check is named"). A process that mounts no CI webhook refuses `ci` ("no CI webhook surface is mounted (ORCH_SURFACES)"). Without a report the job is blocked with `ci_timeout` after `ORCH_CI_TIMEOUT_SECS` |
| A verifier agent | `verifier` | **Honoured**: the dispatcher asks the verifier agent and its `verdict` artifact decides. The deployment or the agent's entry names it (`ORCH_VERIFIER`, `gate.verifier`); a thread may require the source but not choose the agent |

Refusing a source this build cannot honour is deliberate and fails closed: a gate requiring one nothing can answer would wait for a verdict that never comes, and a job would end "done" without the check the operator asked for. `pending_reason` in `gate_config.rs` of `orch-app` says which sources those are and why (none is left). A change that makes one real changes its arm and owns what the source needs beyond it: its settings, its checks in `GateRules::check_verifier` and its cards in the projection.
