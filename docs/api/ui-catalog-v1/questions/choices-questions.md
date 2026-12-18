# Choices: question and option members

| Level | Member | Meaning |
|---|---|---|
| Question | `question` | its title |
| | `help` | a line under the title (at most 300) |
| | `type` | `single` (radio buttons, the default), `multiple` (checkboxes), `select` (a searchable list), `images` (picture tiles), `text` (one line, at most 500), `longText` (text area, at most 2,000) |
| | `multiple` | `true` is the old spelling of `type: "multiple"`; on `select` and `images` it allows several |
| | `required`, `allowOther` | a typed question has no `allowOther` |
| | `default` | a value or list chosen before the person touches anything (the text of a typed question); sent like any answer |
| | `min`, `max` | the fewest and most choices when several are allowed; an "Other" with words counts as one |
| Option | `label`, `description` | title; subtitle (at most 300) |
| | `image` `{sha256, alt}` | a picture of **a file of this thread**, never a URL; `alt` required; only in `images` questions, and required there |
| | `icon` | a [`steps/v1` icon id](../../steps-v1.md) (`agent`, `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`, `web`, `git`, `test`, `file`, `tool`, `opencode`) |
| | `recommended` | a "Recommended" mark |
