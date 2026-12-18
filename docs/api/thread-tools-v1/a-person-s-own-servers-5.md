# A2A extension: thread tools (v1): A person's own servers, part 5

Part 5 of [A2A extension: thread tools (v1): A person's own servers](a-person-s-own-servers.md).

- **A place first.** At most **4** requests at once go to one person's servers and **16** in the whole process; a request waits
  up to **10 s** for its place and is `busy` after. The place is taken **before the lease**, so a request that waits holds no
  credential. (Why: a stranger's server holds a connection and up to 4 MiB of buffered answer as long as it likes, and a lookup
  that never answers pins a thread of the blocking pool that cannot be cancelled. The numbers are constants a deployment
  cannot set yet.)

Next: [part 6](a-person-s-own-servers-6.md).
