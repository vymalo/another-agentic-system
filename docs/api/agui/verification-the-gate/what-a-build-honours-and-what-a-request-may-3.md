# AG-UI binding: Verification (the gate) (12 of 12)

[All parts](../verification-the-gate.md)

The refusal of a source this build cannot honour is deliberate and fail-closed: a gate that required one nothing can answer would
wait for a verdict that can never come, and refusing it is the only way not to end a job "done" without the check the operator
asked for. `pending_reason` in `orch-app`'s `gate_config.rs` says which sources those are and why (none is left: `ci` was refused
until the CI webhook of slice 6, `verifier` until slice 10). A slice that makes one real
changes its arm, and also owns what that source needs beyond it: its own settings, its checks in
`GateRules::check_verifier`, and its cards in the projection. (The verifier was refused the same way until slice 10.)
