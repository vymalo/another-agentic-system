# Questions (v1): purpose and words

Part of [A2A extension: questions (v1)](../questions-v1.md).

## Purpose

An agent sometimes needs the person to decide before it goes on. It asks a **question set**: one to eight questions, each of a fixed kind, with proposed answers where they help. A client draws the set a step at a time, with Back, Skip and Next, a review and Send. The person can always write their own answer, attach files where asked and skip what is optional. The agent gets the answers as data, checked against the set.

Without the extension an agent pauses with a line of text and the person answers with one. That still works: a client that does not activate it and an agent that does not list it are unchanged.

## Words

| Word | Meaning |
|---|---|
| set | The questions asked at one pause, with one `askId`, answered all at once |
| question, option | One step of the set; a proposed answer of a `single` or `multiple` question |
| Other | The free-form answer beside the options, always offered |
| explore | A helper on an option ([part 2](2-answers-and-helpers.md#9-explore-a-helper-on-an-option)) |
| description | One name everywhere: why a question is asked, what an option means, the person's note on an answer |
| skip, Not now | A question left unanswered (only if not required); the whole set skipped, the run goes on |

