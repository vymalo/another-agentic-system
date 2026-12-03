# A2A extension: UI catalog (v1): Version 8: a question that shows what it asks about, and a plan

This page is part of [A2A extension: UI catalog (v1)](../ui-catalog-v1.md).

## 1. The catalog (continued)

### Version 8: a question that shows what it asks about, and a plan

*Requested by the owner, 2026-11-14, when asked which kinds of question an agent should be able to ask: "Images, graphs,... A2UI is
enabled by default so we might as well use it"; [ADR 0067](../../architecture/09-architecture-decisions.md),
slices 9 and 10.* Version 7 gave the questions their kinds; version 8 lets a question **show** things, and makes `Checklist` able to
carry an agent's **plan**.

Version 8 only adds. It changes two components, `Choices` (a question may `show` components of its surface) and `Checklist` (a state
`dropped`, an item `note`), and it writes down two rules about a surface that no schema can say: what a client does when [a surface is
sent again](a-surface-sent-again.md#a-surface-sent-again), and [what a plan is](the-plan.md#the-plan). A surface of version 7 is valid and is drawn and answered as before:
take the additions of this section away and the catalog is version 7's, digest for digest (a test of the web does it).

An agent uses these only when the thread's catalog is **version 8 or more**, or, the better test, when what it wants is in the schema it
was given: `show` among the properties of a question of `Choices`, `dropped` in the `state` of a `Checklist` item. A client that knows
only version 7 is never sent them ([versions](#what-a-client-of-version-7-does)).

#### A question shows

A question of any `type` may carry one more member:

| Member | Meaning |
|---|---|
| `show` | A list of **1 to 4** ids (each a string of 1 to 256 characters) of components **of the same surface**, drawn **with the question**, in the order listed, after its words (`question`, `help`) and before its control |

| Limit | Value |
|---|---|
| Ids in the `show` of one question | 1 to 4 |
| Ids in the `show` of all the questions of one `Choices` | at most 8 |

**What may be shown, a closed list of seven components:** `Text`, `Image`, `Mermaid`, `Code`, `Cards`, `Callout` and `Chart`. Each draws
something to look at; none takes an answer or sends an action to the agent (a `Cards` link, a `Code` **Copy** button and a `Mermaid` or `Chart`
disclosure are controls the person may use, and they only open, copy or show); **none holds other components**, so a shown component can never contain the
question that shows it (this is why no cycle rule is needed). A `Choices` (the question's own or another), a `Column`, a `Stack`,
`Tabs`, `Accordion` and every other component is refused, and so is anything a person can act on. A later version may lengthen the
list (a version that does, says so in the schema's own description); a client refuses a name that is not on *its* list (the rules below).

The components keep their own schemas and their own rules: a shown `Image` is an `Image` (`artifact`, `alt` required), a shown `Chart`
a `Chart`, and so on. A shown `Code`, `Chart` or `Image` is also one of the heavy components of [version 6](version-6-code-and-files.md#version-6-code-and-files):
it is drawn once, and that one place is its question.

**A shown component is drawn where its question is and nowhere else.** An id that some `Choices` of the surface shows is not a child of
anything, a tab or an item: it is reached by `show` only.

**How `show` relates to the picture of an option.** An option of an `images` question has its own picture (`options[].image`, [version
5](1-the-catalog.md#version-5-questions-with-a-title-a-description-and-typed-options)): it is what is chosen. `show` is what the question is *about*: it is
for the question as a whole, on any type, and it does not replace or duplicate an option's picture. An `images` question may have both,
the shown things above the deck.

##### Rules for what a question shows

Checked by the web's validator and by the agent before it asks. Each is a refusal of the **whole surface** (never half drawn), with the
rule name of [section 8](4-in-the-log.md#8-what-the-web-does-with-a-surface), except the first:

| Result | When |
|---|---|
| *pending* | an id of `show` is not a component of the surface **yet**: as a child that has not been sent, the surface is not complete, nothing is drawn and "The interface is not complete yet." is said, until an `updateComponents` brings it. Judged **last**: a surface that is refused for any other reason is refused, whether or not it is also incomplete |
| `schema` | the `show` of a question names an id twice; **one id is shown by two questions** (of one `Choices` or of two); one `Choices` shows more than 8 in all; the component an id names is **not on the list** above (a `Choices`, its own included, a container, a `Table`, a `Gallery`...); `show` is not a list of 1 to 4 strings |
| `schema` | the shown component breaks its own schema: **an `Image` with no `alt` is refused**, never drawn as decoration |
| `expansion` | the shown component is also placed in the surface in another way: **reached from `root`** by the `children` of a `Column`, a `Stack` or another container, the `child` of a `Button` or a card, the `child` of an entry of the `tabs` of a `Tabs` or of the `items` of an `Accordion`. Only what `root` reaches counts: a container that nothing reaches does not place anything |
| `artifact` | a shown `Image` names a file the thread does not hold, or one that is not an image: the rule of [`Image`](1-the-catalog.md#version-4-adr-0032-version-3-plus-image) |

When several rules fail, the result is that of the first step of this order that fails:

1. each component against its own schema and its own rules, in the order of the surface: for a `Choices` the rules of one form that JSON Schema
   cannot say (an id twice in one question, one id shown by two questions of one form, **more than 8** in the form: `schema`); for an `Image`
   its file (`artifact`);
2. the plan rule (`action`);
3. what the forms of the whole surface show: an id shown by two forms, an id that names a component **not on the list** (`schema`);
4. the walk from `root`: a shown component that is also placed (`expansion`);
5. `pending`, last.

So a plan whose `Choices` shows a `Table` is `action` (step 2 comes before step 3), nine ids shown with one of them not yet in the surface is
`schema` (step 1 before step 5), and a `Choices` that shows itself is `schema` (step 3 before step 4). The vectors each break one rule, or
two, as they say.

##### How a client draws what a question shows

| | A client must |
|---|---|
| Place | draw the shown components **inside the question's group** (the group that its words name), after its words and its `help` and before its control, in the order of `show`. The order of the DOM is the order a screen reader meets them: the question, what it asks about, then the control |
| An image | has its `alt` as its name and is never hidden from assistive technology (the schema makes `alt` required, so there is no decorative image); its `caption` is text under it |
| A diagram, a chart | has the text alternative the component already has: the graph's source one click away, the chart's data behind its **Data** disclosure and its accessible name |
| A form that has stopped taking input | still lets the person read, copy and open what it shows: [Answered forms](1-the-catalog-continued.md#answered-forms) switch off the controls of the question, not the **Copy** of a shown `Code` or a link of a shown `Cards` |
| Not part of the answer | nothing shown sends anything or changes the answer: the form's one button, its held state and its answer are what they were |
| A phone | one column; the page never scrolls sideways; both colour schemes |

##### What a client of version 7 does

A `question` of version 7 has no `show` (its schema refuses every member nobody has), so a client that only knows version 7 meets `show`
as it meets any member it does not know: **the whole surface is refused, rule `schema`**, whose reason names the place, `questions.0.show`,
with the raw operations ([section 8](4-in-the-log.md#8-what-the-web-does-with-a-surface)); it **never ignores** the member, for a form that hides what it
asks about is not the form the agent asked. So **an agent never sends `show` to a client of version 7**: it reads the thread's `version`
(or whether `show` is in the schema it was given), exactly as it does for the kinds of version 7. When it wants to show something and
cannot, it puts the words in the question's `help`, and, where it can place components in the surface, puts them **before** the
`Choices` in the same surface (a `Column`), where a client of version 7 draws them above the form, outside its group. The same holds
for `dropped` and `note` of a `Checklist`.
