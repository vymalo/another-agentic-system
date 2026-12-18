# Observed, not patched, continued

Part of [Observed, not patched](observed-not-patched.md).

**Title:** The A2UI docs describe converter features that `0.0.21` does not have

**Problem.** *Verified 2026-09-29.* The A2UI page on assistant-ui.com describes `a2ui:functionCall`
(`openUrl`), the event's `userMessage`, `$field` references for bound inputs and template children
written `{componentId, path}`. `@assistant-ui/react-generative-ui@0.0.21` (the latest on npm, published
2026-09-24; `src/a2ui/convert.ts`) has none of them: `mappedAction` drops a `functionCall` action,
ignores `userMessage`, and `children` must be `{template: {componentId, path}}`. The docs appear to
describe the repository head.

**Proposed change.** None for the package; a note on the docs page, or a release that matches it. The
web lowers what it needs before conversion (an `openUrl` call, a `userMessage`, the current value of
an input) so that the pinned converter can carry it.

