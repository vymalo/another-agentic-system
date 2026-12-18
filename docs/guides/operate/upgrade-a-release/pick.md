# Pick and write the version

Part of [Upgrade a release](../upgrade-a-release.md), after [what a release pins](release.md).

Read the release notes. The changelog, `Chart.yaml` and the app's version files carry one version; `cargo xtask check release-version` refuses a tag where they differ. Then:

- **Argo CD:** change the Application's target revision or chart version and let it sync. The chart at `HEAD` is the development path; a release is the OCI package (ADR 0041).
- **Helm by hand** (*unverified*, no upgrade ran; Helm 4.3.2 is CI's):

```sh [terminal]
helm upgrade another-agentic-system \
  oci://ghcr.io/vymalo/another-agentic-system/charts/another-agentic-system \
  --version X.Y.Z --namespace another-agentic-system -f my-values.yaml
```

Check the version exists first (an anonymous read found `0.9.0` and not `0.10.0`, 2026-11-28):

```sh [terminal]
helm show chart oci://ghcr.io/vymalo/another-agentic-system/charts/another-agentic-system --version X.Y.Z
```

A version change moves the `helm.sh/chart` and `app.kubernetes.io/version` labels, which feed the checksums, so **the orchestrator pods roll once even if nothing else moved**. That is normal.
