# Commands

Part of the [chart](../README.md). Needs Helm 4.3.2 (CI's version, the only major supported since ADR 0105) and Kubernetes 1.37 or later (`kubeVersion`); the chart refuses to render without a host and an issuer.

```sh
helm lint deploy/chart -f deploy/chart/examples/netcup.values.yaml
helm template another-agentic-system deploy/chart --namespace another-agentic-system -f deploy/chart/examples/netcup.values.yaml
sh deploy/chart/tests/render-check.sh                     # the guarantees, asserted on the render and on the refusals
cargo test --manifest-path tools/xtask/Cargo.toml chart::bump_tag   # the tag bump
cargo test --manifest-path tools/xtask/Cargo.toml -- --ignored chart::release_pin   # a release pins a copy by version and digest (needs git and helm)
cargo xtask chart print-config deploy/chart/examples/netcup.values.yaml bin ./orchestrator            # a local binary reads the rendered configuration
cargo xtask chart print-config deploy/chart/examples/netcup.values.yaml docker ghcr.io/vymalo/another-agentic-system/orchestrator:sha-d44f285   # CI's form
```

