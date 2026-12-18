# AG-UI binding: Locale (1 of 14)

[All parts](../locale.md)

## Locale

**Built 2026-11-22, on both sides** ([ADR 0085](../../../architecture/09-architecture-decisions.md),
contract [`locale-v1.md`](../../locale-v1.md)); adam lists the extension whenever `DEFAULT_LOCALE` is set, which the stack's `chat` does (*verified 2026-11-27*: `compose.yaml`, `dev/locale-real-e2e.sh`), and the web sends the member — the tag the page is drawn in, `document.documentElement.lang` (`web/src/features/locale`, `web/e2e/locale.spec.ts`).
