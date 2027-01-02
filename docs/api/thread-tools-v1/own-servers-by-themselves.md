# Own servers that are on by themselves

Part of [a person's own servers](a-person-s-own-servers.md).

A person's own servers are on in their conversations without a switch (ADR 0046, amended 2026-12-30). When the person sends a message, the orchestrator attaches each of their servers that is `ready`, up to the 16 per thread. The commit of the message holds the `tools_attached`, by `system`.

**Switching off.** A server the person switched stays as they left it:

- Afterwards: `PUT /api/threads/{threadId}/tools` settles every server they own at that moment.
- Before the first message: `forwardedProps["vymalo.toolsOff"]: [ids]` on the run that creates the thread. It also leaves out a server of the deployment's `defaultFor`.

A server added later is on from the next message.

**What a screen shows.** `Thread.tools` of `getThread` names what the thread has at the person's next message.

**With a Kombi.** One of the person's whose form names some of their servers gets those only.

**Not by themselves:**

- with a Kombi somebody else made: its maker's words decide what it does with them, so the person switches them on;
- in a thread with somebody else's words;
- in a project with others, whose instructions they may have written: only its "only you" chats take the servers, by switch;
- in a scheduled run or one from GitHub, which has the servers its owner signed for;
- for an API key, or a person without `tools.user.add`.

**In a project nobody else was ever in**, every chat has them by themselves. When somebody joins, the relay offers and calls none of them from then on, and the next message detaches them.

An asked agent or team member that somebody else made never gets the owner's servers, whoever attached them.

**When a server is slow.** The relay waits 10 seconds for its list, then goes on without it. It keeps a list for 5 minutes, and a silent server is left out for 1 minute.

**While the person writes.** `prepareUserTools` has every process read the lists of the person's servers again, when less than 3 minutes are left of them. The message then finds them, and waits for no server. A client calls it at the first letter.
