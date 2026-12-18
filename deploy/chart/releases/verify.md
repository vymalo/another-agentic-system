# Signed and attested

Part of [Releases](../releases.md). Each image digest and the chart get a cosign keyless signature from the workflow. Each image an SPDX SBOM and a provenance attestation (of the publishing run). Check before you pin:

```sh
cosign verify ghcr.io/vymalo/another-agentic-system/orchestrator:X.Y.Z \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-identity-regexp '^https://github\.com/vymalo/another-agentic-system/\.github/workflows/release\.yml@refs/(tags/v|heads/main$)'
gh attestation verify oci://ghcr.io/vymalo/another-agentic-system/orchestrator:X.Y.Z -R vymalo/another-agentic-system
```

The first time, GHCR makes the chart's package (`charts/another-agentic-system`) private: make it public in the package settings, then check an anonymous pull.
