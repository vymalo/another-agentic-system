# Thread as Markdown (v1)

- **Status:** contract written 2026-11-14 for the owner's "LibreChat-grade, client-agnostic" plan
  ([ADR 0067](../architecture/09-architecture-decisions.md), wave 1, slice 6), revised the same day after
  two reviews (one of them a second implementation, from this page alone, that wrote the same bytes). It describes what the web writes;
  no other client of ours exists yet, so it is *unverified* by a second client of ours.
- **What it covers:** how one thread becomes one `.md` file, so that a second client (the Flutter app) given the same thread writes the
  **same file**. The input is the document [`exportThread`](../../orchestrator/schema/chat.cstack) answers (`ThreadExport`, the same data as Export JSON) and
  nothing else: no second request, no clock, no stream state.
- **Conformance vectors:** [`examples/thread-markdown/`](examples/thread-markdown/): each `<name>.export.json` is an input and `<name>.md`
  the file a client MUST write from it, byte for byte. Some are threads the mock orchestrator plays, the rest are written for one rule each
  (hostile messages, titles, failures, truncation, forks, artifacts, blank messages and more). `web/mock/thread-markdown.test.ts` holds
  the web to them, and holds this page to the words the code writes.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

The file is for **people**: to read, keep or paste into a note. A program that needs the log uses the JSON, which is the contract for
machines. **Nothing in the Markdown is anything the JSON export of the same person does not hold**, and what the web shows only on demand
(a step's input and output) is left out on purpose.

## Shape

````markdown
---
format: another-agentic-system/thread-markdown
version: 1
title: "Fix the login"
description: "One line, when the thread has one"
agent: "adam"
thread: "0190aaaa-0000-7000-8000-000000000123"
exported: 2026-11-14T19:09:33Z
---

# Fix the login

## *Person*

> The message as the person wrote it,
> every line behind `> `.

## adam

*2 steps, 1 failed.*

> The answer as the agent wrote it.

- File: `chart.png` (image/png, 70 bytes)
- Artifact: result — Fix it — <https://github.com/acme/demo/pull/1>
````

## The one rule that keeps the structure: a message is a block quote

**What a participant wrote is only ever written as a block quote: every line of it behind `> `, an empty line behind a bare `>`, and the
text otherwise untouched.** The file's own lines (the front matter, the `#` title, the `## <who>` headings, the italic lines and the lists
below) are never inside a quote and never start with `>`. In CommonMark a block quote is a container: an open code fence, an open HTML
block or a heading written inside one cannot escape it, so **nothing a person or an agent wrote can become a heading, a turn or the end of
the file**. A client does not repair anything in a message (it closes no fence, escapes no heading): it quotes it.

**Round trip.** A message's text comes back exactly by removing the first two characters, `> `, of every line of its quote; a line that is
exactly `>` is an empty line. Two cases are stated exactly, because a viewer cannot tell them apart and the file can: an *empty* line is
`>` alone, and a line of spaces keeps them (`>` then a space then the spaces). Trailing spaces **inside** a message are kept, so every line
of a quote may end in spaces; only the end of the whole message is trimmed (below).

What counts as the message: CR and CRLF are read as LF; the lines at the start that hold only spaces (U+0020) and tabs (U+0009) are
dropped; the spaces, tabs and line feeds at the end are dropped. That is all: whitespace here is exactly U+0020, U+0009, U+000A and U+000D,
never a language's idea of it, so a no-break space is text. A message with nothing left is written as `*Empty message.*` for the person and
leaves out the agent's answer.

## More of this page

These sections are on pages of their own:

- [Rules for the document](thread-markdown-v1/rules.md)
- [Sections and headings](thread-markdown-v1/rules-sections.md)
- [An agent's turn](thread-markdown-v1/rules-turn.md)
- [Files and artifacts](thread-markdown-v1/rules-files.md)
- [Interfaces and form answers](thread-markdown-v1/rules-interfaces.md)
- [Forks, branches and errors](thread-markdown-v1/rules-forks.md)
- [Escaping](thread-markdown-v1/escaping.md)
- [The interface placeholder](thread-markdown-v1/interface-placeholder.md)
- [Limitations](thread-markdown-v1/limitations.md)
- [Client recipe for Copy and Quote](thread-markdown-v1/client-recipe.md)
- [What Quote quotes](thread-markdown-v1/quote.md)
