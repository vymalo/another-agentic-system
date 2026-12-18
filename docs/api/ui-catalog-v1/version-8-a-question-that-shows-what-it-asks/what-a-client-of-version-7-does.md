# A2A extension: UI catalog (v1): Version 8: a question that shows what it asks about, and a plan (9 of 9)

[All parts](../version-8-a-question-that-shows-what-it-asks.md)

##### What a client of version 7 does

A `question` of version 7 has no `show` (its schema refuses every member nobody has), so a client that only knows version 7 meets `show`
as it meets any member it does not know: **the whole surface is refused, rule `schema`**, whose reason names the place, `questions.0.show`,
with the raw operations ([section 8](../4-in-the-log/8-what-the-web-does-with-a-surface.md#8-what-the-web-does-with-a-surface)); it **never ignores** the member, for a form that hides what it
asks about is not the form the agent asked. So **an agent never sends `show` to a client of version 7**: it reads the thread's `version`
(or whether `show` is in the schema it was given), exactly as it does for the kinds of version 7. When it wants to show something and
cannot, it puts the words in the question's `help`, and, where it can place components in the surface, puts them **before** the
`Choices` in the same surface (a `Column`), where a client of version 7 draws them above the form, outside its group. The same holds
for `dropped` and `note` of a `Checklist`.
