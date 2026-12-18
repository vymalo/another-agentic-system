# The orchestrator's configuration file: account (4 of 7)

[All parts](../account.md)

1. A role that lacks `account.delete` gets 403 `forbidden`, whatever account it names.
2. A deployment without the section, and every account that is not the caller's, get 404. An administrator gets the same 404. It is the answer for "no such account" and "not yours" ([ADR 0039](../../../architecture/09-architecture-decisions.md)).
3. A `confirm` that is not the key gets 400 `confirmation_mismatch`. Nothing was touched.
4. A person with a standing block of [the kill switch](../../kill-switch.md) gets 403 `person_blocked`. Nothing was touched. The erase works after the lift. An administrator is never blocked.
5. A thread of the person that is queued, working or verifying, or has a running ask, gets 409 `account_busy`. The message says how many threads work. Stop them, wait for them to end, and ask again.

Then the erase goes in this order. Each step is the path of its own record, and each can be repeated.
