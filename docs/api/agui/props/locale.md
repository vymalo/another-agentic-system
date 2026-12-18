# Locale

Contract: [`locale-v1.md`](../../locale-v1.md) (ADR 0085). The adam agent lists the extension whenever `DEFAULT_LOCALE` is set, which the stack's `chat` does. The web sends the member: the tag the page is drawn in, `document.documentElement.lang`.

- **In.** `forwardedProps["vymalo.locale"]` on the run that carries the message, a BCP 47 tag (`"en-GB"`, `"fr-FR"`, `"gsw-CH"`, `"fur-IT"`; `null` or no member: none). It is read on every run, so a value that is not a tag is **400** before the stream (`vymalo.locale must be a BCP 47 language tag, for example en-GB`). It is a hint: nothing else is checked and no message is refused over it.
- **Log.** The `user_message` records it once (`locale`, omitted when none), so a redelivery, an export and a fork carry it. **No frame carries it** and no activity is emitted: a reload, another tab, an export, a fork and a share link show nothing of the interface's language.
- **Capabilities.** No key. The only control is the language picker of the account menu, from the deployment's `ui.languages` of [`GET /api/config`](../../config/file/get-api-config.md).
- **To the agent.** A2A `metadata` `https://agents.vymalo.com/a2a/extensions/locale/v1 = {"locale": "fr-FR"}`, only when the live card read at the send lists `locale/v1` well formed; any other agent gets the plain message. The orchestrator's own messages (a rework, an ask, a verifier's task) carry none.
- With no message to carry it (an action, a cancel, an attach) the member is checked for shape and ignored with a warning.
