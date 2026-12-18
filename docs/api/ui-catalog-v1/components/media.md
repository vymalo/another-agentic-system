# Version 6: media

Group 4: `Gallery`, `LinkPreview`, `Video`, `Audio`. Pictures, videos and sounds are thread files named by `sha256`, never URLs. A `LinkPreview` fetches nothing.

| Component | Properties (the rest are rejected) | Limits | Drawn as |
|---|---|---|---|
| `Gallery` | `images` (required): `artifact`, `alt` (required), `caption`; `title` | 1 to 12 pictures; alt 300; caption 300 | a grid; one opens larger in a dialog with arrow keys and next and previous buttons |
| `LinkPreview` | `url`, `title` (required); `description`; `site` | url 2,048, `http` or `https`; title 200; description 1,000; site 100 | a link in a new tab, the description, site and host; no page, image or favicon is read |
| `Video` | `artifact`, `title` (required); `caption` | title 200; caption 500 | a video with controls, title and download; says so if it cannot play |
| `Audio` | `artifact`, `title` (required); `caption` | title 200; caption 500 | a sound with controls, title and download; says so if it cannot play |

Rules JSON Schema cannot say (the web's; rule `artifact`, the whole surface refused): each `Gallery` picture is an image of the thread. A `Video`'s file is a video and an `Audio`'s a sound. A `LinkPreview`'s `url` follows rule `url` (ADR 0013).

Media plays under `media-src 'self' blob:`, added to the web's policy for this group (browser mode, [ADR 0054](../../../architecture/09-architecture-decisions.md), plays an object URL). No other source is allowed.

The JSON is in [`version-6-media-2.json`](../../examples/ui-catalog/v1/version-6-media-2.json).
