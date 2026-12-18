# A person's prompt library (v1): The variables

This page is part of [A person's prompt library (v1)](../prompts-v1.md).

## The variables

[Vectors: `prompts.json`](../examples/prompts/prompts.json), and the catalog's [`invalid-questions`](../ui-catalog-v1/receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer)

A variable is a **question of the `Choices` schema of the UI catalog, version 8**
([`ui-catalog-v1.md`](../ui-catalog-v1/the-choices-schema-as-the-catalog-holds-it/1-the-catalog-continued.md#the-choices-schema-as-the-catalog-holds-it), `catalog.json`): same members, same bounds, same rules
([version 5](../ui-catalog-v1/1-the-catalog/version-5-questions-with-a-title-a-descripti.md#version-5-questions-with-a-title-a-description-and-typed-options) and
[version 7](../ui-catalog-v1/version-7-more-kinds-of-question/rules-json-schema-cannot-say.md#rules-json-schema-cannot-say)), with these differences, each a refusal (`bad_variable`):

- **the type `images` is refused**, and so is **`show`** and an option's **`image`**: each needs a surface or a thread's files, which a prompt has neither of;
- **`min` and `max` are refused on a question that takes one choice** (the catalog does not say; a prompt is stricter);
- every variable's `id` is unique among the variables (the catalog's rule) and is the name of its reference;
- **every text a person reads is text a prompt may have**: `question`, `help`, an option's `label` and `description`, `yesLabel`, `noLabel`, `unit`,
  `fromLabel` and `toLabel` have **no control character at all** (a line break and a tab included) and no bidirectional control or separator
  ([above](../prompts-v1.md#text-a-person-reads)); a `default` of a `text` or `longText` question has no bidirectional control or separator either. (A database that keeps
  a variable as JSON cannot hold U+0000, so a store that accepted it would answer a retryable-looking 503 for what no retry can save.)

`bad_variable` carries `at`: `variables.<i>` and, when a member is to blame, `.<member>` (an option: `variables.<i>.options.<j>` and `.<member>`). The
rules are tried in this order, **the first that fails is the error**: (1) the variable is an object; (2) members that no question has, and `show`
(alphabetical); (3) `type` is one of `single`, `multiple`, `select`, `text`, `longText`, `confirm`, `number`, `scale`, `date`, `rank` (absent is `single`);
(4) members that this kind does not take, in the table below (alphabetical); (5) each member's own type and bounds, in the order `id`, `question`, `help`,
`required`, `options`, `multiple`, `allowOther`, `default`, `min`, `max`, `yesLabel`, `noLabel`, `minValue`, `maxValue`, `step`, `unit`, `from`, `to`,
`fromLabel`, `toLabel`, `minDate`, `maxDate` (inside `options`, option by option: `value`, `label`, `description`, `icon`, `recommended`); (6) the rules
between members: `multiple` against `type`, the number of options, option values unique, `min` against `max` against the options, and `default` last.

| Kind | Members besides `id`, `question`, `help`, `type`, `required` |
|---|---|
| `single` | `options` (2 to 12), `allowOther`, `default`, `multiple` (only `false`) |
| `multiple` | `options` (2 to 12), `allowOther`, `default`, `multiple` (only `true`), `min`, `max` |
| `select` | `options` (2 to 50), `allowOther`, `default`, `multiple`, `min`, `max` (these two only with `multiple: true`) |
| `text`, `longText` | `default` |
| `confirm` | `yesLabel`, `noLabel`, `default` |
| `number` | `minValue`, `maxValue`, `step`, `unit`, `default` |
| `scale` | `from`, `to` (required), `fromLabel`, `toLabel`, `default` |
| `date` | `minDate`, `maxDate`, `default` |
| `rank` | `options` (2 to 12, no `image`), `default` |

`required` is **`true` when absent, for every kind** (the web reads it so; version 7 says it for the five newer kinds, this page for all). A
`default` is what a client's form starts with; **the server never substitutes it**. **An integer member** (`min`, `max`, `from`, `to`) is any JSON
number whose value is an integer in range: `5`, `5.0` and `5e0` are 5, and `5.5`, a string and a number out of range are refused (`bad_variable` at the
member). A client that writes a whole double as `5.0` (Dart and JavaScript number types do) is not refused for it.

## The audience

[Vectors: `prompts.json`](../examples/prompts/prompts.json)

`audience` is a list of role values, the values of the **roles claim** of a person's credential ([ADR 0045](../../architecture/09-architecture-decisions.md)'s
grammar): each is 1 to `MAX_AUDIENCE_VALUE` bytes, every byte in 0x21 to 0x7E (no space, no non-ASCII); **`"*"` means everybody and is only allowed alone**.
At most `MAX_AUDIENCE` values, **counted once each**: `["a", "a"]` is `["a"]`. The server stores and returns the set sorted by bytes. Empty is private.
A violation is `bad_audience`.

**Who sees a shared prompt:** a caller sees it when the audience holds `"*"` or **one of the values of their roles claim, compared byte for byte**
(`Team` is not `team`). **There is no administrator exception**: `admin` sees what its own roles claim sees, like anybody ([ADR 0039](../../architecture/09-architecture-decisions.md)).
The roles are the credential's, **as given**, not the roles that `auth.roles` defines. A sharer MAY name roles they do not hold, `"*"` included.

**What a person who is not the owner sees** of a shared prompt: `id`, `name`, `title`, `description`, `body`, `variables`, `revision`, `updatedAt` and
`own: false`. **Never** the owner, the audience, or when it was created. Nobody outside the audience gets any answer that says the prompt exists:
**404, the same as for an id that never existed**, on `getPrompt`, `renderPrompt`, `updatePrompt` and `deletePrompt` alike. An **audience member** gets
`getPrompt` and `renderPrompt` (200) and a 404 for the two writes: a prompt is changed by its owner.

**The permission.** A write whose **resulting** audience is not empty needs **`prompts.share`** (`getMe` lists it for a holder): no role holds it by
default and `admin` does not imply it. So an `updatePrompt` that leaves a share in place (it names no `audience`, and the prompt is shared) by a person
who no longer holds it is a **403 `forbidden`**: only `audience: []` and `deletePrompt` are accepted from them. Unsharing and deleting need nothing.

## The answer

[Vectors: `render.json`; the catalog's `vectors`, `whole-answers` and `invalid-questions`](../ui-catalog-v1/receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer)

The request of `renderPrompt` is `{revision?, answers}`. `answers` is the [Choices answer](../ui-catalog-v1/4-in-the-log/choices-answers.md#choices-answers) of the prompt's variables:
**exactly one entry per variable, once each, in variable order**, each `{id, values, other?, text?}`. A prompt has no free-input box, so a request with a
`note` is refused. The server **never repairs** an answer (no trimming, no clamping, no sorting, no default) and says the **first** rule that fails:

- the **whole answer** first: `answers` missing or not a list: `unknown` (`question: "*"`); a `note` member: `unexpected` (`*`); the entries are not the
  variables, once each, in order (an entry that is not an object, a missing, extra, repeated or reordered id): `unknown` (`*`);
- then **each variable, in order**, the first rule that fails (below). The error says `question`, the variable's id, and `rule`.

The rules of the **five newer kinds** (`confirm`, `number`, `scale`, `date`, `rank`) are those of
[the catalog's table](../ui-catalog-v1/receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer) and its 133 vectors. The older types are written here, since the catalog leaves them to
the receiver:

| Type | Entry members | Rules, in this order |
|---|---|---|
| `single`, `select` (one choice) | `id`, `values`, and `other` only with `allowOther` | `values` is a list, else `unknown`; a member not allowed, `unexpected`; nothing given (no `values`, no `other`) and required: `required`; more than one of a value and an `other`: `too_many`; a value that is not a string or not an option's `value`: `not_offered`; an `other` that is not a string, is empty or has a control character (any but U+0009, as for a `text` question): `grammar`; an `other` over 500 scalar values: `too_long` |
| `multiple`, `select` with `multiple: true` | the same | `values` a list, `unexpected`; `required`; each value an option's (`not_offered`); **no value twice** (`repeated`); **in the order of the options** (`out_of_order`); an `other` as above; then the number of choices (the values and the `other`) against `max` (`too_many`) and `min` (`too_few`); an unanswered optional question has no count to check |
| `text`, `longText` | `id`, `values`, `text` | `values` a list, `unexpected`; `values` is not empty: `not_offered`; no `text` and required: `required`; a `text` that is not a string, is empty, or has a control character (a `text` question: any but U+0009; a `longText`: any but U+0009 and U+000A): `grammar`; over 500 (`text`) or 2,000 (`longText`) scalar values: `too_long` |

`unexpected` is a member other than the entry's allowed ones (`other` without `allowOther`, `text` on a choice question, `other` or `text` on a newer kind).
**The rule names are a closed list:** `unknown`, `unexpected`, `required`, `too_many`, `too_few`, `not_offered`, `repeated`, `out_of_order`, `too_long`,
`grammar`, `below_min`, `above_max`, `off_step`, `not_a_permutation`. A decimal is compared exactly (a scaled integer, never a float); a date is a real
calendar day.

## Render

[Vectors: `render.json`](../examples/prompts/render.json)

`renderPrompt` writes **nothing** and returns `{text, revision}`. The text is the body's segments, in order: literal text as it is (escapes resolved), and
for each reference **the variable's answer, written by its kind**:

| Kind | Renders as |
|---|---|
| `single`, `select` (one choice) | the chosen option's **label**, or the `other` words |
| `multiple`, `select` with several | the labels in the order of the options joined by `", "`, then the `other` last |
| `text`, `longText` | the `text`, verbatim |
| `confirm` | `yes` or `no`, whatever the labels say |
| `number` | the decimal string as sent (`2.50` stays `2.50`; the `unit` is not written) |
| `scale` | the whole number as sent |
| `date` | `YYYY-MM-DD` as sent |
| `rank` | `1. <label>; 2. <label>; ...` in the person's order |

An **optional variable left unanswered** (`values: []`, no `other` or `text`) renders as the **empty string**: no line is removed and **the default is
never used**. There is **no second pass**: a value that holds `{{y}}` is written as it is. Nothing is trimmed. Before building anything, the server adds up the
sizes: if the text would be over `MAX_RENDERED_BYTES` it is **422 `rendered_too_long`** and nothing is built.

If the request holds a `revision` that is not the prompt's current one, it is **409 `stale_revision`**: the person filled in a form for a body that has
changed. Without one the current prompt is rendered, and the answer says which `revision` it used.

## Errors, and which wins

[Vectors: `requests.json`](../examples/prompts/requests.json)

| | |
|---|---|
| 400 `bad_request` | the body is not one JSON object of the route's members (an unknown member, **a member twice in any object of the request, a variable's, an option's or an answer's included**, a member of the wrong type, `null` for any member, a lone surrogate, a body over `MAX_REQUEST_BYTES`, a `revision` that is not `^[1-9][0-9]{0,18}$`, `updatePrompt` with nothing to change besides `revision`), or a path id of the wrong form |
| 400 `bad_scope`, `bad_cursor` | `scope` is not `all`, `mine` or `shared`; `cursor` is not a prompt id |
| 400 `bad_name`, `bad_title`, `bad_description`, `bad_body`, `bad_reference`, `bad_variable`, `undeclared_variable`, `unused_variable`, `bad_audience` | a save the rules above refuse, with `at` (and `offset` for a reference) |
| 401, 403 `no_access` | no sign-in; the roles grant nothing |
| 403 `forbidden` | a write whose resulting audience is not empty, by a person without `prompts.share` |
| 404 | an id that is not the caller's and is not shared with them, or that does not exist; a write by a non-owner |
| 409 `name_taken` | the person already has a prompt of that name |
| 409 `too_many_prompts` | the person holds `MAX_PROMPTS` |
| 409 `stale_revision` | `updatePrompt`, `deletePrompt` (when it names a `revision`) and `renderPrompt` (when it names one): the prompt has changed since |
| 415 | the media type is not **exactly `application/json`** (a parameter such as `charset` is allowed, the case is ignored) |
| 422 `invalid_answer` | the answer does not fit the variables; the members `question` (a variable's id, or `"*"`) and `rule` |
| 422 `rendered_too_long` | the text would be over `MAX_RENDERED_BYTES` |
| 503 | the store cannot answer |

**When two errors apply, the first of these wins.** For every route: 401, 403 `no_access`, then 415, then the shape of the request (400 `bad_request`,
`bad_scope`, `bad_cursor`; a path id of the wrong form). Then:

- `createPrompt`: **403 `forbidden`**, then the values in the order `name`, `title`, `description`, `body` (its size and characters), the references'
  grammar, the variables (each in order), `undeclared_variable`, `unused_variable`, `audience`; then, in the store, 409 `name_taken` and then
  `too_many_prompts`.
- `updatePrompt`: **404**, then **403 `forbidden`** (judged on the resulting audience), then **409 `stale_revision`**, then the values of the whole prompt as
  it would be (the same order), then 409 `name_taken`. A request that changes nothing writes nothing and keeps the revision (the revision is still
  checked).
- `deletePrompt`: 404, then 409 `stale_revision`. `renderPrompt`: the shape of the body (400), 404, 409 `stale_revision`, then 422.

A **write is one statement**, so there is no half-saved prompt. A revision is a string of decimal digits; it grows with every write across all
prompts, and **no revision is given twice**.

## What the server logs

A body, a title, an answer and a role value are **in no log line, trace or error text**: the request log holds the method and the path (which holds only
ids), a body that does not parse is answered in fixed words, and a problem names positions and ids and never quotes a value. A prompt is in no thread, no
fork and no export.
