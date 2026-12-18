# Steps, pages and long threads

## What a step is

An entry is one of these, oldest first:

- a message of the person, `person`;
- a final message of an agent, `@member`, or `agent.<id>` when the agent runs no member or several that cannot be told apart;
- a step that ended, `@member [step]`: kind, label and state, never input or output;
- a hand-off note, `@member [note to @a @b]`;
- the result of a fanned-out member, `@member [result]`;
- the reason of a checkpoint, `@member [checkpoint]`.

A partial message, a status and a token count are not entries. The core writes the label, never the text. Every later line of a text is indented by two spaces and control characters are gone, so no line reads as the start of an entry.

## Pages

A page holds at most 10 KiB of entries. A longer entry is cut on a character boundary and its piece says `continues: true`. The next page goes on from the byte where this one stopped. The cursor is opaque. A cursor this thread did not give is refused: `that cursor is not one this thread gave`.

## A long thread

A thread of more than 100,000 events is read from its **newest end**: the steps are those after `afterSeq`, which the result says. The start moves only in steps of 10,000 events, so a window holds 90,000 to 100,000 events and a cursor stays good while the thread grows.

When the start moves, an old cursor is refused and the member reads again from the start. Events before the window are not read. Labels come from the team events inside the window, so an agent named before it is labelled `agent.<id>`.
