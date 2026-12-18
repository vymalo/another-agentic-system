# A2A extension: UI catalog (v1)

**A record.** `ui-catalog/v2` replaced this extension in the A2UI v1.0 cutover ([ADR 0075](../architecture/09-architecture-decisions.md), built 2026-11-20); v1 is no longer detected. [`ui-catalog-v2.md`](ui-catalog-v2.md) is what is built and wins where the two differ. It keeps this page's components, forms and answers unchanged in meaning and links here for them. Read "is" and "sends" in the past.

- **URI:** `https://agents.vymalo.com/a2a/extensions/ui-catalog/v1`
- **Status:** ➖ retired · contract accepted 2026-10-01; built through catalog version 8, then replaced by [v2](ui-catalog-v2.md)
- **Decided in:** [ADR 0023](../architecture/09-architecture-decisions.md); the A2UI transport is ADR 0013; the optional-extension pattern is ADR 0008.

Read in this order:

1. [Transport](ui-catalog-v1/transport.md): overview, handshake, digest, card, message, refetch.
2. [Components](ui-catalog-v1/components.md): the document and versions 1, 3, 4 and 6.
3. [Questions](ui-catalog-v1/questions.md): `Choices`, versions 2, 5 and 7.
4. [Answers](ui-catalog-v1/answers.md): the answer, receiving it, vectors, degradation.
5. [Version 8](ui-catalog-v1/version-8.md): `show`, the checklist, surfaces sent again, the plan.
6. [The web and what was verified](ui-catalog-v1/web.md).
