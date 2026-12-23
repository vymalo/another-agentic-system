# Locale: what the build changes

Part of [the locale extension (v1)](../locale-v1.md).

| Place | Change |
|---|---|
| Orchestrator | the validated `LocaleHint` and `LocaleListing` (`crates/core/src/locale.rs`); the card read and activation (`crates/agent-a2a/src/locale.rs`); `locale` on `SendRequest` and on the `delegate` and `steer` outbox rows; the `forwardedProps` key and its 400 (`crates/app/src/locale.rs`, `crates/surface-agui`); `cargo xtask dev e2e locale` |
| [`agui.md`](../agui.md) | the inbound key, and the statement that nothing is projected |
| [`extensions.md`](../extensions.md), [`README.md`](../README.md) | the row |
| Web | the page's tag, `document.documentElement.lang`, on the run that carries a message (`web/src/features/locale/lib/locale.ts`, `web/e2e/locale.spec.ts`); a picker of the deployment's `ui.languages`, kept in the browser, with `<html lang>` following it before first paint |
| adam-rs | reads the tag and answers in it. Built: `crates/adam-service/src/config.rs` reads `DEFAULT_LOCALE`, and `serve` lists `locale/v1` with it. |

[Conformance](conformance.md) lists what a build is tested for.
