# Answering a hand-off

A member's hand-off waits for the person unless the preset says `after` or `auto`. **Only the thread's owner answers it.** Anyone else gets a 404. In a [chat of a shared project](../shared-projects-v1/chats.md#agents-and-teams) it is the person who asked.

The procedure is `decideHandoff(threadId, proposal, body)`. `proposal` is the hand-off's number, from 1, carried by the `vymalo.handoff` card and the `handoff_proposed` event. The body is `{decision, note?, to?}`:

| `decision` | Also | The hand-off |
|---|---|---|
| `approve` | nothing | goes to the members it named, with the member's note |
| `edit` | `note`, not blank, at most 8 KiB | goes with the person's note instead |
| `redirect` | `to`: member names, each once, not the proposer | goes to these members instead |
| `stop` | nothing | does not go; the floor is the person's |

The answer is 200 with `{proposal, decision, to, capped}`. `to` lists the members that get it, none for `stop`. `capped` is true when a redirect went over `maxHandoffs`: nothing is routed, and `team_capped` is written.

| Status and `code` | Meaning |
|---|---|
| 400 | An answer a person cannot give (`auto`, `expired`), a note with `approve` or `stop`, members without `redirect`, a bad note or a bad number |
| 403 `person_blocked` | [An operator blocked](../kill-switch.md) the person. They can still answer `stop` |
| 422 `not_team_thread` | The thread has no team |
| 422 `bad_redirect` | `to` is empty, repeats a member, or names a stranger or the proposer |
| 409 `no_pending_handoff` | No hand-off waits |
| 409 `stale_handoff` | `proposal` is not the one that waits, or an answer or timer won the race. |

What is written and what a client sees: [after the answer](after-answer.md).
