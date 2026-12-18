# The S9 scenario: does an external authorization's header reach the model, and is the balance checked?

sys#334 S9 puts **Agent Router** (the former Envoy AI Gateway) in front of the model endpoint. **Authorino**, through Envoy Gateway's external authorization, adds the run's `Authorization` and `x-account-id` to the upstream request. It refuses a run whose person has nothing left to spend. The chart's injector (`values.yaml` `injector`) is that deployment. This directory proves it with the **real Authorino** over gRPC and a **WireMock gateway**:

- **the gateway saw the credential and the account, and the agent's own `Authorization` is replaced, not appended;**
- **the balance is the ledger's** (ANR-669): credit reaches the gateway; zero and unknown accounts get **`402`** and the journal does not move.

```sh
cargo xtask cluster spike-up     # about 5 minutes first time (images ~1.5 GB)
cargo xtask cluster spike        # the proof
cargo xtask cluster spike-down   # deletes the cluster
```

CI: `.github/workflows/agent-router-spike.yml`, on pull requests touching this directory; not a release gate.

## Parts

- [Result](readme/result.md), [continued](readme/result-2.md)
- What it builds: [1 to 4](readme/setup.md), [5 and 6](readme/setup-2.md), [7 to 9](readme/setup-3.md)
- [The inotify prerequisite](readme/inotify.md)
- [The checks](readme/checks.md), [the balance checks](readme/checks-2.md), [proofs they can fail](readme/proofs.md)
- [What it does not prove](readme/limits.md)
- [The bridge at the cluster's versions](readme/bridge.md)
