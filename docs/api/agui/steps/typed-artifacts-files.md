# Typed artifacts: kept files and rendering

A file an agent handed over that the artifact store **kept** (ADR 0032: the event's `file`) is `kind: "file"` with:

- `href`: relative to the API's origin, the route the **viewer** reads the file by. For the owner `/api/threads/<thread>/artifacts/<sha256>` (`getArtifact`). For a share-link reader the link's own: `/api/shared/<token>/artifacts/<sha256>` signed in (`getSharedArtifact`) or `/api/public/shared/<token>/artifacts/<sha256>` for anybody (`getPublicSharedArtifact`). See [shared threads](../share/shared-thread.md).
- `sha256` (64 lower-case hex digits) and `size` (bytes).
- `filename?`: the agent's name, cleaned; untrusted text.
- `preview`: `"image"` (png, jpeg, gif, webp, svg: served inline, an SVG sanitized), `"text"` (`text/plain`, `application/json`) or `null` (an attachment only).
- `mimeType` is the type the worker **sniffed**; the bytes are never in a frame.

A client tells a kept file from the other `file`s by `href`. It fetches the file only from `href` (never from `uri`). It draws `preview: "image"` as an `<img src>` and `"text"` as text. It offers every file as a download (`?download=1`) and draws nothing for `preview: null`. The web is the one exception. It reads a PDF or xlsx/ods file of at most 10 MiB through `href`, and draws the first pages or rows itself. The API does not change.

The fields derive from agent output. A client may link `url` because the projection checked it (`https`, no user information, no backslash). A card naming a pull request's repository and number shows what its own `url` says. It adds the host when it is not well known (the web: off github.com and gitlab.com). When the URL names neither, it shows the bare host.
