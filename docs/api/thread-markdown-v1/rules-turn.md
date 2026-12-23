# Thread as Markdown: an agent's turn

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

**Order in an agent's section.** The steps line, the answer, the interfaces, one list of files and artifacts, then the errors and failures. Interfaces keep the order each surface was first shown. The rest keep event order. A turn with nothing to write has no section.

| Part | Rule |
|---|---|
| The answer | Read as in ADR 0031. For each `messageId` the last event is its text, at the place of its first event. In a turn the answer is the last message with `purpose: answer`, else the last with no `purpose`. Working words, earlier messages and blank messages are not in the file. It is a block quote. |
| Steps | Left out, except one italic line: `*1 step.*` or `*<N> steps.*`, with `, <M> failed` before the full stop when some ended `failed` (`*2 steps, 1 failed.*`). N counts the distinct step ids of the turn whose `kind` is not `message`, by last state. A step's label, `detail`, `input` and `output` are never written. |
| A member's failure | A `turn_finished` whose `outcome` is `failed`, with a `member` and a `reason` that is not blank, writes two blocks. The first is `*<member> couldn’t finish. <member> said:*`, with `@` and the member's name as a code span. The second is the reason as a [short string](escaping.md), in a block quote. It does not name the section. Without a reason, nothing is written. |
