# Shown components, and clients of version 7

The components keep their own schemas and rules: a shown `Image` is an `Image` (`artifact`, `alt` required). A shown `Code`, `Chart` or `Image` is also a heavy component of [version 6](../components/code-and-files.md): drawn once, and that one place is its question. **A shown component is drawn where its question is and nowhere else:** an id some `Choices` shows is not a child of anything. `show` is what the question is *about*, for the question as a whole on any type; it does not replace an option's picture (`options[].image`), and an `images` question may have both, the shown things above the deck.

## What a client of version 7 does

A version 7 question has no `show`, so such a client meets it as any unknown member: **the whole surface is refused, rule `schema`**, the reason naming `questions.0.show`, with the raw operations. It **never ignores** the member: a form that hides what it asks about is not the form the agent asked. **An agent never sends `show` to a client of version 7**: it reads the thread's `version` or the schema. When it cannot show, it puts the words in `help` and, where it can place components, puts them **before** the `Choices` in the same surface (a `Column`), where a version 7 client draws them above the form. The same holds for `dropped` and `note` of a `Checklist`.
