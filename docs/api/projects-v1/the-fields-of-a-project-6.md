# Projects (v1): The fields of a project: The members

Part 6 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

### The members

`members` is a list of `{email, role}`. `email` is as a thread's `owner` is: an e-mail address, lower-cased by the server, at most `MAX_EMAIL` bytes;
**the owner is not in the list** and an address is named once, whatever its case. `role` is `member` (the only role in v1). **Who a member is allowed
to be** is the workspace's: an address that does not belong to the workspace is refused as `bad_members` at `members.<i>.email` (*proposed*; see
[Open](../../architecture/09-architecture-decisions.md), the invitation flow).

| Who | May |
|---|---|
| the owner | everything below, and change or archive the project |
| a member (cloud) | read the project, start a chat in it, **clean up a worktree** and be told what was cleaned (the owner's, row 19); change nothing of the project |
| anyone else | nothing: 404 |

Next: [part 7](the-fields-of-a-project-7.md).
