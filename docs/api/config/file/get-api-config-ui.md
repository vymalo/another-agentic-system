# GET /api/config: the ui members

- `ui.history` is present only on a process that serves the history route ([history](../../history.md), [ADR 0059](../../../architecture/09-architecture-decisions.md)): its presence is the capability. `projection` is the version of the frames this build writes; `maxTurns` is `server.history.maxTurns`. Neither is a key of `ui.history`.
- `ui.languages` is the list the web offers as interface languages ([ADR 0085](../../../architecture/09-architecture-decisions.md), [locale](../../locale-v1.md)), BCP 47 tags validated at startup. A malformed, empty, duplicated or over-long list is exit 78. Default `en-GB`, `fr-FR`, `gsw-CH`, `fur-IT`. A client that does not know the key offers no picker.
- The contract test checks 200 with exactly `{ "search": …, "ui": … }` and 401 without an identity.
