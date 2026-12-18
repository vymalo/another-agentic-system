# A person's prompt library (v1)

- **Status:** contract written 2026-11-15 for the owner's "LibreChat-grade, client-agnostic" plan
  ([ADR 0067](../architecture/09-architecture-decisions.md), wave 1, slices P1, P2 and P4), decided by
  [ADR 0070](../architecture/09-architecture-decisions.md). It describes what the orchestrator does and what the web's mock server does. The web has
  its page **My prompts** (`/prompts`: list, create, edit, delete, copy a shared prompt; `web/README.md` "A person's prompt library", built 2026-11-15,
  proven on the mock only); the `/` menu of the message box and the form that draws a prompt's variables (built 2026-11-18, proven on the mock only); and the
  sharing control (Share, Change sharing, Stop sharing, and the dialog that names the roles; built 2026-11-18, proven on the mock only). *Verified 2026-11-15*: the
  Postgres store's tests (the conformance suite and its own) ran on PostgreSQL 16.15 locally, and the Rust API and the mock pass the same vectors; the
  scenario `dev/prompts-e2e.sh` on the whole stack is the pull request's CI run. *Unverified*: a client other than the web's mock.
- **What it covers:** the six routes [`listPrompts`](../../orchestrator/schema/chat.cstack), `createPrompt`, `getPrompt`, `updatePrompt`, `deletePrompt` and `renderPrompt`
  (`/api/prompts`), and the rules a server follows so that **every server and every client agree on what a prompt is, which prompts a person sees, and the
  exact text a filled prompt becomes**: what a reference is, what a variable is, what an answer is, how the text is built, and in which order errors win.
  The same library is served as **MCP prompts** by the orchestrator's MCP server (`prompts/list`, `prompts/get`, [below](prompts-v1/the-routes-in-short.md#the-same-library-as-mcp-prompts)).
  `orch_core::prompt` (`orchestrator/crates/core/src/prompt.rs`, Rust) and `web/mock/prompts.ts` (TypeScript) are two
  implementations of this page, and a third reads it the same way.
- **Conformance vectors:** [`examples/prompts/`](examples/prompts/): `references.json` (a body to its segments, or its error), `prompts.json` (a whole
  save to `ok` or its error), `render.json` (a prompt, an answer and the text, or the refusal) and `requests.json` (raw requests and the status and `code`
  each is answered with). The Rust core reads the first three and also the catalog page's `vectors`, `whole-answers` and `invalid-questions` blocks
  ([`ui-catalog-v1.md`](ui-catalog-v1/receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer)); the Rust API reads the last two over HTTP and `prompts.json` through `createPrompt`; the
  mock's tests read all four; a test of each holds this page's constants to the code.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

A prompt is **its owner's**: nobody else reads it unless the owner shares it with a role, and then the others read it and render it and nothing else. The
server enforces this; a client only offers the screen. `admin` reads no prompt that is not its own ([ADR 0039](../architecture/09-architecture-decisions.md)).

## Constants

| Name | Value | Meaning |
|---|---|---|
| `MAX_PROMPTS` | 100 | the most prompts one person holds |
| `MAX_NAME` | 32 | the longest `name`, in characters |
| `MAX_TITLE` | 120 | the longest `title`, in Unicode scalar values |
| `MAX_DESCRIPTION` | 500 | the longest `description`, in Unicode scalar values |
| `MAX_BODY_BYTES` | 16384 | the longest `body`, in UTF-8 bytes |
| `MAX_VARIABLES` | 8 | the most variables of a prompt |
| `MAX_AUDIENCE` | 32 | the most roles a prompt is shared with |
| `MAX_AUDIENCE_VALUE` | 64 | the longest role value, in bytes |
| `MAX_RENDERED_BYTES` | 32768 | the longest rendered text, in UTF-8 bytes |
| `MAX_REQUEST_BYTES` | 65536 | the largest request body |
| `PAGE` | 100 | the most prompts one `listPrompts` answer holds |

## Units

A **length** is counted in Unicode scalar values (an emoji is one), the unit of JSON Schema's `maxLength`; **except the body and the rendered text, which
are counted in UTF-8 bytes**. An **offset** in an error is counted in **UTF-16 code units** (an emoji is two), as in
[`thread-search-v1.md`](thread-search-v1.md) and `Mention`. A JSON string with a lone surrogate is not text: the request is a 400 `bad_request`. The
server **never trims** anything it is given: white space at either end of a title is an error, and a text answer is rendered as sent (the client trims
what a person typed, as the catalog says).

## The recipe

[Diagram: the sequence of a person using a prompt, and of an owner sharing one.]

```mermaid
sequenceDiagram
  accTitle: Interaction: a person's prompt library (v1)
  participant C as Client
  participant S as Server
  C->>S: getConfig (has "prompts"?)
  C->>S: listPrompts (summaries, no bodies)
  C->>S: getPrompt (body, variables, revision)
  Note over C: draw variables as a Choices form with the client's own catalog renderer
  C->>S: renderPrompt (answers, revision)
  S-->>C: text
  Note over C: put the text in the composer for the person to edit, then send it as an ordinary message
```

**Using a prompt** (any person):

1. If `getConfig` has no `prompts`, offer no library.
2. `listPrompts` (`scope=all`, the default) gives summaries: `name`, `title`, `description`, `variableCount`, `own`. Sort for display by `name`
   yourself: the server orders by `id`. Page with `nextCursor` until it is absent.
3. `getPrompt` for the one chosen: `body` and `variables` (questions of the UI catalog) and the `revision`.
4. Draw `variables` as a [`Choices`](ui-catalog-v1.md) form **with the client's own catalog renderer** and the person's answers as the catalog's answer
   (`answers`, one entry per variable, in order). **A client that cannot draw a kind of question does not offer the prompt** (it may say why). With no
   variables, send `answers: []` and draw nothing.
5. `renderPrompt` with the `answers` and the `revision` of step 3 (a 409 `stale_revision` means the prompt changed: read it again). The answer's `text` is
   what the person edits in the message box and sends as an **ordinary message**: nothing here sends it.
6. **Shared text is text.** A client MUST draw a prompt's `title`, `description` and `body` as plain text, never as Markdown or HTML of the author's, and
   MUST NOT run anything in it.

**Owning prompts:** `createPrompt`; `updatePrompt` with the `revision` last read (a 409 `stale_revision` means read again and redo); `deletePrompt`.
Offer the sharing control only when `getMe` lists `prompts.share`. A prompt the person shared before they lost the permission stays shared and
**frozen**: the only writes accepted are the one that empties `audience` and the delete. **A person who lost `prompts.share` cannot edit a shared
prompt (not its title, not its body) without unsharing it first**: the edit that leaves the share in place is a 403 `forbidden`, and a client says so
(offer "stop sharing" beside the edit).

[Diagram: the life of a prompt.]

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a person's prompt library (v1)
  [*] --> Private: createPrompt (audience empty)
  [*] --> Shared: createPrompt (needs prompts.share)
  Private --> Shared: updatePrompt audience (needs prompts.share)
  Shared --> Private: updatePrompt audience [] (needs nothing)
  Shared --> Shared: updatePrompt (needs prompts.share)
  Private --> [*]: deletePrompt
  Shared --> [*]: deletePrompt (needs nothing)
```

## The fields of a prompt

[Vectors: `prompts.json`](examples/prompts/prompts.json)

| Member | Rule | Error |
|---|---|---|
| `name` | `^[a-z0-9][a-z0-9-]{0,31}$`; **unique per person** (it is the `/name` of the `/` menu) | 400 `bad_name`; 409 `name_taken` |
| `title` | 1 to `MAX_TITLE` scalar values; no control character (U+0000 to U+001F, U+007F to U+009F) and no [bidirectional control or separator](#text-a-person-reads); **not** starting or ending with U+0020, U+0009, U+000A or U+000D | 400 `bad_title` |
| `description` | 0 to `MAX_DESCRIPTION` scalar values (absent is empty); no control character except U+0009 and U+000A, and no bidirectional control or separator | 400 `bad_description` |
| `body` | 1 to `MAX_BODY_BYTES` UTF-8 bytes; no control character except U+0009, U+000A and U+000D (so **no U+0000**: a database cannot store it); not only U+0020, U+0009, U+000A and U+000D | 400 `bad_body` |
| `variables` | 0 to `MAX_VARIABLES` questions ([below](prompts-v1/the-variables.md#the-variables)); absent is `[]` | 400 `bad_variable` (a count above 8 is `at: "variables"`) |
| `audience` | 0 to `MAX_AUDIENCE` distinct role values; absent is `[]` (private) | 400 `bad_audience` |

<a id="text-a-person-reads"></a>**Text a person reads** (a title, a description, and the texts of a variable below) refuses, besides the control characters of its
row, the **bidirectional embeddings, overrides and isolates (U+202A to U+202E, U+2066 to U+2069) and the line and paragraph separators (U+2028, U+2029)**,
with the same error as a control character: a shared title that reorders what follows it can pass for another person's. The zero-width joiners, the
left-to-right and right-to-left marks and everything else stay allowed (scripts and emoji need them). The body is judged by its own row and is not
changed by this. **A client draws these fields as plain text** (see step 6 of the recipe).

The **id** is made by the server: `p-` and 12 characters of `[a-z0-9]`. It is global: the id alone names a prompt, so a person in the audience
fetches a shared prompt without knowing who wrote it. A path id that is not of that form is a 400 `bad_request`.

## References

[Vectors: `references.json`](examples/prompts/references.json)

The body is **text with references**: `{{id}}` where `id` is a variable's id, `[A-Za-z0-9_.:-]{1,64}` (case matters). The body is read left to
right, one scalar value at a time, keeping its UTF-16 offset:

1. A `\` followed by `{{` is an **escape**: it writes a literal `{{`, and reading continues after the two braces. Any other `\` is a literal `\`. So
   `\{{x}}` is the text `{{x}}` (no reference), and `\\{{x}}` is the literal `\` followed by the escape: the text `\{{x}}`, no reference.
2. An unescaped `{{` MUST be followed by an id and then exactly `}}`. Anything else is **`bad_reference`**, with `at: "body"` and `offset`, the UTF-16
   offset of that `{{`: `{{ x }}` (white space), `{{}}`, `{{x}`, `{{x`, `{{{x}}}` (the `{{` at offset 0 is followed by `{`), `{{a{{b}}}}` (nested), an id of
   65 characters and an id with a character outside the set (`{{café}}`).
3. A lone `}}`, a `{x}` and a lone `{` are literal text.
4. An id may be used any number of times: every use gets the value.

A body reads into **segments**: literal text, with escapes resolved, and references. `references.json` gives, per body, the segments (a string for
literal text, `{"ref": "id"}` for a reference; adjacent literals are one) or the error.

After the variables are valid, **the first reference whose id is not a variable** is `undeclared_variable` (`at: "body"`, its `offset`), and then
**the first variable, in order, that no reference uses** is `unused_variable` (`at: "variables.<i>"`).

## More of this page

These sections are on pages of their own:

- [The variables](prompts-v1/the-variables.md#the-variables)
- [The audience](prompts-v1/the-variables.md#the-audience)
- [The answer](prompts-v1/the-variables.md#the-answer)
- [Render](prompts-v1/the-variables.md#render)
- [Errors, and which wins](prompts-v1/the-variables.md#errors-and-which-wins)
- [What the server logs](prompts-v1/the-variables.md#what-the-server-logs)
- [The routes, in short](prompts-v1/the-routes-in-short.md#the-routes-in-short)
- [The same library as MCP prompts](prompts-v1/the-routes-in-short.md#the-same-library-as-mcp-prompts)
- [Limitations (what this is not)](prompts-v1/the-routes-in-short.md#limitations-what-this-is-not)
- [API gaps found](prompts-v1/the-routes-in-short.md#api-gaps-found)
