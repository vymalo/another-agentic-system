# A2A extension: UI catalog (v1): 1. The catalog (continued) (4 of 8)

[All parts](../1-the-catalog-continued.md)

**When a client meets a kind it does not know** (an old client opening a thread that moved on, or a client of version 7 opening
a later one's), it refuses the **whole surface**, visibly, as [section 8](../4-in-the-log/8-what-the-web-does-with-a-surface.md#8-what-the-web-does-with-a-surface) says. **This is the `schema` refusal and never the "needs a newer version" placeholder**: that placeholder is for a *component* the client lacks (rule 3 of section 8), and a `type` is a member of a component the client has, so an unknown `type` is refused as `schema` even when the thread's version is higher (the case `"type": "slider"` of `surfaces`): a client
of version 6 draws the refusal of rule `schema` whose reason names the place of the `type` (`questions.1.type`), with the raw operations. It
**never guesses** a control (a text box for an unknown kind would send an answer the receiver expects in another shape).
The person then answers **in words, by a message**. So the one rule on the agent that asks with these kinds is: **the
`question` of every question is a complete sentence a person can answer in a message** (with its options or bounds in its `help`),
and **a message sent while the ask is open is the answer**: the agent reads it as the answer to the whole form, as it would
a version 6 form that could not be drawn.
