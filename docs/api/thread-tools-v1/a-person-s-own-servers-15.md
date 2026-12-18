# A2A extension: thread tools (v1): A person's own servers, part 15

Part 15 of [A2A extension: thread tools (v1): A person's own servers](a-person-s-own-servers.md).

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a person's own servers
  [*] --> Read: tools/list or tools/call
  Read --> NotOnEndpoint: no definition for the owner, the feature off, or detached
  Read --> NeedsSignIn: state is not connected
  Read --> Busy: no place within 10 s
  Read --> NotReachable: today's egress lists refuse it
  Read --> Lease: connected
  Lease --> NeedsSignIn: the broker says the credential ended
  Lease --> CouldNotBeHad: the broker or its store is down, or the definition moved twice
  Lease --> NotReachable: the broker's own fetch was refused by the guard
  Lease --> Read: the definition moved while the credential was leased (once)
  Lease --> Connect: a fresh lease, for the revision the URL was read from
  Connect --> NotReachable: the guard refuses the address at the connection
  Connect --> NeedsSignIn: the server answers 401, or 403 with a challenge
  Connect --> Refused: the server answers 403 with no challenge
  Connect --> Served: the server answers
  NotOnEndpoint --> [*]: -32602, no step
  Busy --> [*]: left out, or a failed step
  Refused --> [*]: left out, or a failed step, no state changes
  NeedsSignIn --> [*]: left out, or a failed step
  NotReachable --> [*]: left out, or a failed step
  CouldNotBeHad --> [*]: left out, or a failed step
  Served --> [*]: the result, one step
```

Next: [part 16](a-person-s-own-servers-16.md).
