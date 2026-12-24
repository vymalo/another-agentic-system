# Limits: meters

Part of [Limits](../limits.md).

Each resource sits behind a meter that reads one kind of use. A new resource is a new meter and one more variant of the resource enum.

- **Runs at once:** the store admits under the person's lock, so nothing is read first. A deferred job is unfinished: it counts until it ends.
- **Messages:** a query over the log.
- **Tokens:** the usage ledger.
- **Sandbox time:** the usage ledger, the seconds of the commands in the person's sandboxes ([sandbox time](sandbox-time.md)).
- **Threads:** the person's threads in the store, archived ones included.
- **File storage:** the bytes the person uploaded, from the person-files store.

Threads and files have no window and no moment when room frees: they fall only when the person erases something. Their `Retry-After` is a fixed 60 seconds.

## What they do not count

- Files an agent hands over (artifacts): they belong to a thread, not to a person's upload.
- A fork's copy of the files its messages name: the copy counts, but a fork is never refused for it.
- The same upload twice: it is one file.

Two requests at once may both pass a `threads` or `fileStorage` rule by one item: these are read before the write, not admitted inside it. The [sandbox size](sandbox.md) rules have no meter: a sandbox's size belongs to the agent.
