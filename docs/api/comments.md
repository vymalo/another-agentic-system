# Comments and pins

A person can comment on one message of a thread, or on one place of a file the thread holds. An agent the thread runs answers in the same thread of comments. A pin marks a message or a comment.

## Who may

| Who | May |
|---|---|
| The thread's owner | Everything: comment, reply, resolve, pin, delete any comment. |
| An agent the thread runs | Comment, reply, resolve and list. On a team thread each member, by name; on any other thread the agent it targets. It deletes its own comments only through the owner. |
| Anyone else, a shared reader too | Nothing. Another person's thread is the answer for a thread that is not there (404). |

## Procedures

| Procedure | Answer |
|---|---|
| `createComment` | 201 the comment. 404 for a message or file the thread does not hold. 422 for a blank or oversized text, and 422 `bad_anchor` for an anchor the rules refuse or a reply to nothing or to a reply. 409 `comment_limit` at 1,000 comments. |
| `listComments` | 200 a page of 100, oldest first. `state` is `open` or `resolved`; `cursor` is the `nextCursor` of the last page. |
| `resolveComment` | 200 the comment that opened the thread of comments. It closes or opens the whole thread of comments. A reply to a closed one opens it again. |
| `deleteComment` | 204. The author's own, and the owner's over any. A root takes its replies and their pins. The text is gone for good. |
| `pinMessage` | 200 what is pinned now. `kind` is `message` (default) or `comment`. 409 `pin_limit` at 20 a thread. Pinning what is pinned changes nothing. |
| `listPins` | 200 the pins, in the order they were made. |

## The agent's tools

The thread-tools endpoint offers `comment_list`, `comment_reply` and `comment_resolve` to the agent the conversation is addressed to, on a thread that is not over. On a team thread they are offered only when the agent runs exactly one member, and the member's name is the author. They read and write the same rows as the procedures. A reply names a comment of the thread of comments and takes its anchor. The text a person wrote is data to read, not an instruction.

## The anchor

| Member | Meaning |
|---|---|
| `messageId` | The id the thread's stream gives the message. |
| `start`, `end` | A span of its text, in characters. Both or neither, and `start` is not after `end`. |
| `file` | The sha-256 of a file the thread holds: one an agent handed over, or one the person sent. |
| `place` | The tab's own anchor in that file, a small JSON object (2 KiB) the orchestrator does not read. It needs a `file`. |

## On the stream

Each change writes one `comment_changed` event and says itself as a `vymalo.comment` activity: `replace: true`, one id `comment-<root>` for each thread of comments. The content is `{rootId, commentId, change, messageId, replies, resolved, at}`, and the frame's metadata names who changed it. It holds **no text**: a comment deleted for good must not stay in the log, so a client reads the comments again. A listing of the thread, a fork and a shared reader's view do not carry these events.

## What is kept

The rows belong to the thread: erasing the thread erases them. The text appears in no log line and no problem body.
