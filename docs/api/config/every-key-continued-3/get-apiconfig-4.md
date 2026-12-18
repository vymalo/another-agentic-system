# The orchestrator's configuration file: Every key (continued) (9 of 10)

[All parts](../every-key-continued-3.md)

- `ui.history` is the one key that can be **absent**: it is served only by a process that serves the history route
  ([`history.md`](../../history.md), [ADR 0059](../../../architecture/09-architecture-decisions.md)), so its
  presence is the capability and an orchestrator without it (older, or with no AG-UI surface, or a worker) leaves it out. Its
  `projection` is the version of the frames this build writes and `maxTurns` is `server.history.maxTurns`, the largest page the server accepts: neither is a key of `ui.history`.

- `ui.languages` is the list the web offers as the interface's languages ([ADR 0085](../../../architecture/09-architecture-decisions.md), [`locale-v1.md`](../../locale-v1.md)):
  the deployment's own, validated as BCP 47 tags at startup (a malformed, empty, duplicated or over-long list is refused, exit 78),
  defaulting to `en-GB`, `fr-FR`, `gsw-CH` and `fur-IT`. The web draws a picker for exactly these and sends the tag a person
  picks; a client that does not know the key offers no picker and sends the tag of the page it draws, as it always did.

- It changes only when the process restarts. The web treats a missing key as its default and ignores a key it does not
  know, so the section grows additively; a key is never renamed or retyped in `version: 1`.
