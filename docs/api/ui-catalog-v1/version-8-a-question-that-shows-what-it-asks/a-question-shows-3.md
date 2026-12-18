# A2A extension: UI catalog (v1): Version 8: a question that shows what it asks about, and a plan (4 of 9)

[All parts](../version-8-a-question-that-shows-what-it-asks.md)

**A shown component is drawn where its question is and nowhere else.** An id that some `Choices` of the surface shows is not a child of
anything, a tab or an item: it is reached by `show` only.

**How `show` relates to the picture of an option.** An option of an `images` question has its own picture (`options[].image`, [version
5](../1-the-catalog/version-5-questions-with-a-title-a-descripti.md#version-5-questions-with-a-title-a-description-and-typed-options)): it is what is chosen. `show` is what the question is *about*: it is
for the question as a whole, on any type, and it does not replace or duplicate an option's picture. An `images` question may have both,
the shown things above the deck.
