# Observed, not patched

Part of [Upstream twins of the patches](../UPSTREAM.md).

Two things the plan expected to patch turned out not to need it in this web, and three more were met
by the A2UI renderer (slice 13); all are real in the package and are drafted here in case the owner
wants them upstream. **None is filed.**

## Activities before any assistant message are dropped from a restored history

**Title:** `fromAgUiMessages` drops an activity message that precedes every assistant message

**Problem.** `conversions.ts` attaches an `activity` message to the assistant message before it and
skips it when there is none (`if (ownerIndex === -1) continue;`). A producer that reports progress
before it says anything, as ours does (`vymalo.status: working` opens every run), loses those
activities on every restore from a `MESSAGES_SNAPSHOT` or a history adapter, while the same run
streamed live keeps them.

Continued: [observed-not-patched-2](observed-not-patched-2.md).
