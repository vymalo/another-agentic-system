# Upstream twins of the patches

Every file in this directory but one patches `@assistant-ui/react-ag-ui@0.0.62` (the exceptions, `zod@4.6.5.patch` and `zod@3.25.76.patch`, are at the end) (`patchedDependencies` in
[`../pnpm-workspace.yaml`](../pnpm-workspace.yaml)). The policy, in short: each patch has an
upstream issue or pull request, a patch is deleted when a pinned release contains the fix, and
nothing is filed without the owner's say-so. **None of the texts below has been filed** (drafted
2026-09-29); each patch file starts with a comment that says so and points here. When one is filed,
replace "not yet filed" in the patch header and in the section below with the link.

Repository: <https://github.com/assistant-ui/assistant-ui> (the package is
`packages/react-ag-ui`). Facts are *verified 2026-09-29* against the published package
`@assistant-ui/react-ag-ui@0.0.62` (`dist/` and `src/` as shipped) and `@ag-ui/client@1.0.0`.

Continued: [UPSTREAM-2](UPSTREAM-2.md).
