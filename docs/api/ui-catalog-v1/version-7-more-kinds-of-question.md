# A2A extension: UI catalog (v1): Version 7: more kinds of question

This page is part of [A2A extension: UI catalog (v1)](../ui-catalog-v1.md).

## 1. The catalog (continued)

### Version 7: more kinds of question

Version 7 changes `Choices` only, and only by adding: a Choices of version 2 to 6 is valid and is drawn and answered as
before. It adds five **kinds** of question, five more values of a question's `type`: a yes or no (`confirm`), a number
(`number`), a point on a short scale (`scale`), a calendar day (`date`) and a list to put in order (`rank`). The
questions of the other six types are not touched. The schema of the whole `Choices`, which this version moves here
because it is the one that holds every kind, is [at the end of this section](the-choices-schema-as-the-catalog-holds-it.md#the-choices-schema-as-the-catalog-holds-it).

An agent asks with these kinds only when the thread's catalog is **version 7 or more**, or, the better test, when the
`type` it wants is in the `enum` of the `Choices` schema it was given. How it learns that, and what both sides do
when it is not so, is [Versions and degradation](1-the-catalog-continued.md#versions-and-degradation).

| `type` | The person | Members of the question (the rest of the kind's members are refused) | The answer's `values` |
|---|---|---|---|
| `confirm` | answers yes or no, in the agent's two phrases | `yesLabel` and `noLabel` (each 1 to 40 characters; "Yes" and "No" when absent); `default`: `"yes"` or `"no"`, **the safe answer**, chosen before the person touches anything (a string, never a list) | `["yes"]` or `["no"]`, whatever the labels say |
| `number` | types a number | `minValue`, `maxValue`, `step` (decimal strings: [the grammar](#the-decimal-and-the-date)); `unit` (1 to 20 characters, shown beside the box); `default` (a decimal string) | one decimal string: `["12.5"]` |
| `scale` | picks a point from a short run of whole numbers | `from` (0 or 1; 1 when absent), `to` (2 to 10, **required**, above `from`); `fromLabel`, `toLabel` (1 to 60 characters: the words at the two ends); `default` (a whole number as a string) | one whole number as a string: `["4"]` |
| `date` | picks a day | `minDate`, `maxDate` (`YYYY-MM-DD`); `default` (a date) | one date: `["2026-12-15"]` |
| `rank` | puts the options in order, the best first | `options`: 2 to 12, each `value`, `label` and optionally `description`, `icon`, `recommended`, **no `image`**; `default`: every option's `value` once, as a list: the order the list **starts** in, never an answer by itself | **every** option's `value` once, in the person's order: `["c", "a", "b"]` |

Every kind also has the members all questions have: `id`, `question`, `help` and `required` (as in
[version 5](1-the-catalog.md#version-5-questions-with-a-title-a-description-and-typed-options)); **`required` is `true` when it is absent**.
A member belongs to its kind: `yesLabel` on a `number`, or `step` on a `date`, is refused, and so is a member of a kind on any
of the six older types (`step` on a `single`, `unit` on a `text`). None of the five has `multiple`, `allowOther`, `min` or
`max`, and only a `rank` has `options`. A `default` is **a string** for `confirm`, `number`, `scale` and `date` and **a list**
for `rank`: a one-element list on a `number` is a refused question, not a form that is read as a string.

#### The decimal and the date

A `number` is **a decimal string, never a JSON number**, in the question (`minValue`, `maxValue`, `step`, `default`) and in
the answer. The reason is the wire: an A2A server holds a number of a message's metadata as a double
([section 5](4-in-the-log.md#5-to-the-agent-the-extension)), so `0.1`, `12.50` or a number of sixteen digits would not come out as it went in. A
string comes out as it went in, and the receiver reads it with its own decimal type.

| | Grammar | Notes |
|---|---|---|
| decimal | `-?(0\|[1-9][0-9]{0,14})(\.[0-9]{1,6})?` | ASCII digits only, a minus sign (never a plus), a point (never a comma), no leading zero (`05`), no exponent (`1e3`), no space, no thousands separator, at most 15 digits before the point and 6 after. Zero has no sign: `-0`, `-0.0` and `-0.000000` are refused, `0`, `0.0` and `0.000000` are not. `2.50` is allowed and equals `2.5`. Refused as well: `1.`, `.5`, `+1`, `1e3`, `1,5`, a space or a line break anywhere, and a digit that is not ASCII (`٣`, `３`) |
| whole number (`scale`) | `0\|[1-9][0-9]?` | `7`, never `07` or `7.0` |
| date | `YYYY-MM-DD` | four digits of year (0001 to 9999), two of month and two of day, **a day that exists** in the proleptic Gregorian calendar (`2028-02-29` yes, `2027-02-29` and `2026-04-31` no) |

Decimals are **compared as exact decimals**, never through floating point: `1000.5` is above `1000`, and `0.1 + 0.2` is `0.3`.
A value is **on the step** when it is `minValue` (or `0` when the question has none) plus a whole number of `step`s, exactly
(`step: "0.5"` from `0`: `250.5` yes, `250.25` no; the count of steps may be negative: from `-5` by `2.5`, `-2.5` is on the step). `step` is above zero. A date is a **calendar day, not an instant**: it has no
time and no zone, it is the same day everywhere, and no client or receiver converts it (a client that builds it from a local
time and sends the UTC form is wrong). Dates compare as text, which is right because the form is fixed-width.

**Trimming.** The **client** trims what a person typed before it builds the answer (a person's stray space is not a mistake worth
a refusal); the **receiver never trims**: a value with white space in it is `grammar`. **Locale.** The wire form never depends on
locale: a decimal always has a point and a date is always `YYYY-MM-DD`. What a client *displays* may follow the viewer's locale
(the point may be shown as a comma by a client that converts on the way in and out, a day may be written out in the viewer's
language), as long as what it sends is the wire form.

#### Rules JSON Schema cannot say

Checked by the web's validator (a refusal of the whole surface, rule `schema`, whose reason names the question and says what
to change) and by the agent before it asks. They hold for a Choices of any version, on top of
[version 5's](1-the-catalog.md#version-5-questions-with-a-title-a-description-and-typed-options):

- a kind takes no `options` (except `rank`, which takes 2 to 12, none with an `image`), and none of `multiple`, `allowOther`,
  `min` and `max`; a member of one kind is not on another;
- `minValue` is at most `maxValue`, `step` is above zero, `minDate` is at most `maxDate` and both are real days, `to` is above
  `from`, and a `scale` has a `to`;
- a `default` has the shape of its kind (a string, or for `rank` a list); the same value in the other shape is a refused question;
- every `default` is an answer the kind accepts under [the rules below](receiving-an-answer.md#receiving-an-answer): inside the bounds, on the step, a
  real day, `yes` or `no`, every option once. A `rank` without a `default` starts in the order of its options.

The cases of [`invalid-questions`](receiving-an-answer.md#receiving-an-answer) below are questions every one of these rules refuses.

#### How a client draws them, and what it checks

A client **validates before it sends** and holds the button, with the reason in words next to the control, until every question
is valid; it sends nothing a receiver would refuse. The receiver checks again ([below](receiving-an-answer.md#receiving-an-answer)): a form is only as
trustworthy as the client that drew it. What a client must do:

| Kind | Control | Must |
|---|---|---|
| `confirm` | two radio buttons, the yes first, in a `radiogroup` | name the group with the question; arrows move; the safe answer is chosen when there is a `default`; a state that is never told by colour alone; when the question is optional, a **Clear answer** control that returns it to no answer |
| `number` | a text box (`inputmode="decimal"`, not a browser number box: its locale and exponent forms are not this grammar) with the `unit` beside it | take only the grammar and say it in the error ("Use digits and a point, like 12.5"); say the bound or the step that is broken ("The most is 1000 EUR"); the unit is in the control's name |
| `scale` | the points as radio buttons in a `radiogroup`, `fromLabel` by the first and `toLabel` by the last | each point has its number as its name, and the words at the two ends are the **description** of the first and the last point (`aria-describedby`), not part of the name; arrows move; at most 11 points fit a phone's width by wrapping; when the question is optional, a **Clear answer** control |
| `date` | a native date control with `min` and `max` (or a text box for `YYYY-MM-DD`, which then says the format) | send the control's own `YYYY-MM-DD` and nothing built from a `Date`; say the bound that is broken |
| `rank` | an ordered list; each item has a **Move up** and a **Move down** button named with the item ("Move Beta up") | be fully operable by keyboard without drag and drop (drag may exist as an extra); say the new place in words after each move ("Beta, 1 of 3"); a button at the end of the list that cannot move says so **in words** in the same polite status line ("Cost is already first") and keeps the focus, and a consecutive message differs from the last so that it is announced again; the focus stays on the button that was used, in both directions; until the person has moved an item or pressed **Keep this order**, a required rank is not answered, **whether or not it has a `default` and on a second ask too** (the order the list starts in is the agent's, or the person's earlier one, and is not an answer until they say it is); when the question is optional, a **Clear answer** control returns it to untouched |

Every control has an accessible name (the question's words, with "(optional)" when it is not required; for a group, the name of its legend), its `help` is linked as
its description, **a required question that has no answer yet says what it needs next to the control, in words linked to it** ("Choose yes or no", "Enter a number", "Move an item, or keep the order, to answer"), a button that holds the form back stays reachable by keyboard and says why (`aria-disabled`, linked to the hint), a list is a list to a screen reader (`role="list"`), an error is words linked to the control and never a colour, and a target is at least 44 CSS pixels. The
chat shows the answer as the person's own, with the labels they saw: `Delete it` for `yes`, `250.5 EUR`, `7`, the day written
out in the viewer's own locale, a rank as a numbered list; a question the person skipped says "No answer".

#### The answer

The answer is the [Choices answer](4-in-the-log.md#choices-answers) of version 5, **unchanged in shape**: one entry per question, in question
order, `{id, values}`. Every kind puts what the person gave in `values`, as strings, and sends no `other` and no `text`:

```json answers
{"context": {"answers": [
  {"id": "ship", "values": ["no"]},
  {"id": "budget", "values": ["250.5"]},
  {"id": "nps", "values": []},
  {"id": "when", "values": ["2026-12-15"]},
  {"id": "order", "values": ["risk", "speed", "cost"]}
]}}
```

`values` of a `rank` is the one place where the **order is the person's**; an untouched optional `rank`, and an optional `confirm`, `scale`, `number` or `date` that was cleared, is `[]`; everywhere else it is the order of the options. A
question that is not required and was left alone has `values: []`, as in version 5: that is how "the person did not answer" looks
for every kind (there is no separate "declined" member), and a required question is never sent empty.
