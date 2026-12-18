# API catalogue: the document

Part of [the API catalogue](../api-catalog.md).

The body is a Linkset in JSON ([RFC 9264](https://www.rfc-editor.org/rfc/rfc9264.html)) with one member, `linkset`, an array of link contexts.

| Context | `anchor` | Members |
|---|---|---|
| The catalogue itself (first) | `{origin}/.well-known/api-catalog` | `item`: one target per API (`href` is its anchor, `title` its name). `api-catalog`: other catalogues, when configured. |
| One per API | The API's root URL, absolute | The relations below. |

Every relation is an array, even for one target (RFC 9264 section 4.2.2). A target has `href` (required, absolute), `type` and `title`, each left out when unset.

| Relation | Required | Points to |
|---|---|---|
| `service-desc` | one of the two | The machine-readable description (OpenAPI). List it only when the document exists. |
| `service-doc` | one of the two | The documentation a person reads. |
| `status` | yes | The API's health endpoint. |
| `service-meta` | no | Other machine-readable metadata. |

**Versions.** A major version is its own API entry with its own anchor path (`/v1`, `/v2`); the version is in the path and `title`. 

**Authentication.** Not in the catalogue: a caller reads it from the API's documentation and the `401`. The catalogue is public: links, never data.

**What it lists.** Only APIs a caller reaches at this origin. The load check refuses a link with a path segment `admin`, `internal`, `metrics`, `debug`, `pprof` or `actuator`. It also refuses a link with credentials or a fragment, and an anchor with a query.
