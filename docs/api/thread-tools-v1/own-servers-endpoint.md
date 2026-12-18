# Thread tools: a person's server on the endpoint

Part of [a person's own servers](a-person-s-own-servers.md).

- **`tools/list`.** The definition is read, a fresh lease is taken from the broker, and the server is listed through a client that judges every connection. Tools are named `<id>__<tool>` as for any server, with these exceptions:
  - `annotations` are dropped (a stranger's hints are not believed), `description` is cut at 2 KiB and `title` at 256 bytes, and there are no `icons`.
  - `timeoutSecs` is 65 (60 s plus the margin of 5; not yet settable).
  - The listing is bounded: at most 10 pages, 200 tools and 4 MiB per response.
  - Left out: a tool whose input schema exceeds 64 KiB of JSON, and one named with the credential it was lent.
  - Left out: every tool past the 200th.
  - An output schema over 64 KiB is dropped. The log says how many, never which.
  - A server that cannot be used is left out and logged by id and reason.
- **A place first.** At most 4 requests at once go to one person's servers and 16 in the process. A request waits up to 10 s for its place and is `busy` after. The place is taken before the lease, so a waiting request holds no credential.
  - Why: a stranger's server can hold a connection and up to 4 MiB of buffered answer as long as it likes. A lookup that never answers pins an uncancellable blocking-pool thread.
  - The numbers are not yet settable.

More: [calling it](own-servers-call.md).
