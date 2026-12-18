# AG-UI binding: Locale (2 of 14)

[All parts](../locale.md)

- **In:** `forwardedProps["vymalo.locale"]` on the run that carries the message, a BCP 47 tag (`"en-GB"`, `"fr-FR"`, `"gsw-CH"`,
  `"fur-IT"` today; `null` or no member: none). Read on every run, so one that is not a tag is **400** before the stream. It is a
  hint, so nothing else is checked and no message is ever refused over it.
- **Log:** the `user_message` records it once (the log is the state, so the hint is replayable), and **no frame carries it**: there is
  no `vymalo.locale` on any frame and no activity is emitted for it. A reload, another tab, an export, a fork and a share link show
  nothing of the interface's language.
- **Out:** nothing.
- **Capabilities:** no key. The interface draws one control for it — the language picker of the account menu, from the deployment's `ui.languages` of [`GET /api/config`](../../config/every-key-continued-3/get-apiconfig.md#get-apiconfig) (ANR-957) — and nothing else: the tag is the client's own state.
- **To the agent:** only when the live card read at the send lists `locale/v1` well formed; any other agent is sent the message it
  always was. The orchestrator's own messages (a rework, an ask, a verifier's task) carry none.
